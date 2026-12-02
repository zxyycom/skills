//! Eagle V4 resource library adapter. Eagle owns all library writes.

mod http;
mod index;
mod projection;
mod service;
pub(super) mod write;

#[cfg(test)]
#[path = "eagle/write/edit/publication_tests.rs"]
mod successor_publication;
#[cfg(test)]
mod tests;

use self::http::{Loopback, Tool, Transport};
use super::byte_copy::valid_sha256 as valid_hash;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::HashSet,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const OBJECT_TAG: &str = "resource-next-object-v1";
const RECORD_TAG: &str = "resource-next-record-v1";
const HEAD_TAG: &str = "resource-records-current-v1";
const REVISION_TAG: &str = "resource-records-revision-v1";
const RECORD_FORMAT: &str = "resource-next-eagle-record-v1";
const SNAPSHOT_FORMAT: &str = "resource-next-snapshot-v1";

pub(super) enum IndexAccess {
    Current,
    Maintenance,
}

pub(super) struct Eagle {
    library: PathBuf,
    library_id: String,
    transport: Box<dyn Transport>,
    index_cache: Option<PathBuf>,
    fixed_index_id: Option<String>,
    fixed_trial: bool,
    fixed_trial_seed: Option<String>,
    fixed_writer: RefCell<Option<File>>,
    fixed_attempt: Option<write::FixedAttempt>,
    #[cfg(test)]
    fixture_cache_home: Option<PathBuf>,
    read_snapshot: RefCell<Option<index::Loaded>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    name: Option<String>,
    is_deleted: Option<bool>,
    #[serde(default)]
    tags: Vec<String>,
    annotation: Option<String>,
    file_path: Option<PathBuf>,
    thumbnail_path: Option<PathBuf>,
    no_thumbnail: Option<bool>,
}

impl Eagle {
    pub(super) fn open(
        library: &Path,
        library_id: &str,
        access: IndexAccess,
    ) -> Result<Self, String> {
        let fixed = fixed_id_from_env()?;
        if fixed.is_none() && matches!(access, IndexAccess::Current) {
            return Err(index::INDEX_REQUIRED.into());
        }
        let trial = index::FixedTrial::from_environment(library, library_id)?;
        let fixed_trial = trial.is_some();
        let fixed_trial_seed = (fixed_trial && fixed.is_some())
            .then(trial_seed_from_env)
            .transpose()?;
        let transport =
            service::configured_transport(library, library_id, fixed.as_deref(), trial)?;
        let mut eagle = Self::with_transport(library, library_id, transport)?;
        eagle.fixed_index_id = fixed;
        eagle.fixed_trial = fixed_trial;
        eagle.fixed_trial_seed = fixed_trial_seed;
        Ok(eagle)
    }

    fn with_transport(
        library: &Path,
        library_id: &str,
        transport: Box<dyn Transport>,
    ) -> Result<Self, String> {
        if library_id.trim().is_empty() {
            return Err("Eagle INVALID_ARGUMENT: missing library ID".into());
        }
        let library = canonical(library, "target library")?;
        if !library.is_dir() || library.to_str().is_none() {
            return Err("Eagle INVALID_ARGUMENT: target is not a directory".into());
        }
        let eagle = Self {
            library,
            library_id: library_id.into(),
            transport,
            index_cache: None,
            fixed_index_id: None,
            fixed_trial: false,
            fixed_trial_seed: None,
            fixed_writer: RefCell::new(None),
            fixed_attempt: None,
            #[cfg(test)]
            fixture_cache_home: None,
            read_snapshot: RefCell::new(None),
        };
        eagle.check_path()?;
        Ok(eagle)
    }

    fn check_path(&self) -> Result<(), String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct AppInfo {
            library_path: PathBuf,
        }
        let info: AppInfo = serde_json::from_value(
            self.transport
                .call(Tool::AppInfo, json!({"property":"libraryPath"}))?,
        )
        .map_err(|_| "Eagle PROTOCOL_ERROR: missing app library path")?;
        if !info.library_path.is_absolute()
            || !same_path(
                &canonical(&info.library_path, "active library")?,
                &self.library,
            )
        {
            return Err("Eagle WRONG_LIBRARY: active path differs from target".into());
        }
        Ok(())
    }

    fn items(&self, params: Value) -> Result<Vec<Item>, String> {
        let items: Vec<Item> = serde_json::from_value(self.transport.call(Tool::Get, params)?)
            .map_err(|_| "Eagle PROTOCOL_ERROR: invalid item_get data")?;
        let mut ids = HashSet::new();
        if items
            .iter()
            .any(|item| !valid_item_id(&item.id) || !ids.insert(&item.id))
        {
            return Err("Eagle PROTOCOL_ERROR: invalid/duplicate item ID".into());
        }
        Ok(items)
    }

    fn tagged_page(&self, tag: &str, limit: usize, offset: usize) -> Result<Vec<Item>, String> {
        let items =
            self.items(json!({"tags":[tag],"fullDetails":true,"limit":limit,"offset":offset}))?;
        if items.len() > limit || items.iter().any(|item| !item.tags.iter().any(|t| t == tag)) {
            return Err(format!(
                "Eagle PROTOCOL_ERROR: invalid discovery page for {tag}"
            ));
        }
        Ok(items)
    }

    fn tagged(&self, tag: &str) -> Result<Vec<Item>, String> {
        const PAGE: usize = 500;
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        loop {
            let more = self.tagged_page(tag, PAGE, found.len())?;
            if more.iter().any(|item| !seen.insert(item.id.clone())) {
                return Err(format!(
                    "Eagle PROTOCOL_ERROR: duplicate discovery for {tag}"
                ));
            }
            let done = more.len() < PAGE;
            found.extend(more);
            if done {
                return Ok(found);
            }
        }
    }

    fn by_id(&self, id: &str) -> Result<Option<Item>, String> {
        let mut items = self.items(json!({"ids":[id],"fullDetails":true,"limit":2}))?;
        if items.len() > 1 || items.first().is_some_and(|item| item.id != id) {
            return Err("Eagle PROTOCOL_ERROR: item_get returned a different ID".into());
        }
        Ok(items.pop())
    }

    // Never derive a path from an Eagle ID or open metadata/thumbnail paths.
    fn original(&self, item: &Item, expected: &str) -> Result<File, String> {
        self.original_for_verification(item, valid_hash(expected))
    }

    fn original_for_verification(&self, item: &Item, verify_content: bool) -> Result<File, String> {
        self.original_with_path(item, verify_content)
            .map(|(file, _)| file)
    }

    fn original_with_path(
        &self,
        item: &Item,
        verify_content: bool,
    ) -> Result<(File, PathBuf), String> {
        let observed = item
            .file_path
            .as_deref()
            .filter(|path| path.is_absolute())
            .ok_or("Eagle ORIGINAL_UNVERIFIED: no absolute original path")?;
        let file = canonical(observed, "item original")?;
        if same_path(&file, &self.library) || !within(&file, &self.library) {
            return Err("Eagle ORIGINAL_UNVERIFIED: original outside bound library".into());
        }
        check_thumbnail(item, observed, &file, verify_content)?;
        if !fs::metadata(&file).is_ok_and(|meta| meta.is_file()) {
            return Err("Eagle ORIGINAL_UNAVAILABLE: not a regular file".into());
        }
        let original = File::open(&file).map_err(|e| format!("Eagle ORIGINAL_UNAVAILABLE: {e}"))?;
        Ok((original, file))
    }

    fn open_bound_object(&self, id: &str, expected: &str) -> Result<File, String> {
        if !valid_item_id(id) || !valid_hash(expected) {
            return Err("Eagle INVALID_OBJECT: invalid ID or expected SHA-256".into());
        }
        self.check_path()?;
        let item = self.by_id(id)?.ok_or("Eagle ITEM_NOT_FOUND: object")?;
        let original = self.original(&item, expected)?;
        self.check_path()?;
        Ok(original)
    }

    fn verified_object(&self, id: &str, expected: &str) -> Result<File, String> {
        use std::io::Seek;
        let mut original = self.open_bound_object(id, expected)?;
        verify(&mut original, expected)?;
        original
            .rewind()
            .map_err(|e| format!("Eagle ORIGINAL_UNAVAILABLE: {e}"))?;
        self.check_path()?;
        Ok(original)
    }
}

fn fixed_id_from_env() -> Result<Option<String>, String> {
    match std::env::var("RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID") {
        Ok(id) if valid_item_id(&id) => Ok(Some(id)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        _ => Err("Eagle INVALID_ARGUMENT: invalid RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID".into()),
    }
}

fn trial_seed_from_env() -> Result<String, String> {
    let seed = std::env::var("RESOURCE_RECORDS_EAGLE_TRIAL_SEED_TAG")
        .map_err(|_| "Eagle INVALID_ARGUMENT: bind RESOURCE_RECORDS_EAGLE_TRIAL_SEED_TAG from initialization receipt")?;
    index::valid_trial_seed(&seed)
        .then_some(seed)
        .ok_or_else(|| "Eagle INVALID_ARGUMENT: invalid fixed trial seed tag".into())
}

fn check_thumbnail(
    item: &Item,
    observed: &Path,
    file: &Path,
    verify_content: bool,
) -> Result<(), String> {
    let Some(thumb) = &item.thumbnail_path else {
        return Ok(());
    };
    let aliases = same_path(thumb, observed)
        || fs::canonicalize(thumb).is_ok_and(|resolved| same_path(&resolved, file));
    if aliases && (item.no_thumbnail != Some(true) || !verify_content) {
        return Err("Eagle ORIGINAL_UNVERIFIED: original aliases thumbnail".into());
    }
    Ok(())
}

fn canonical(path: &Path, stage: &str) -> Result<PathBuf, String> {
    fs::canonicalize(path).map_err(|e| format!("Eagle {stage}: {e}"))
}

fn same_path(a: &Path, b: &Path) -> bool {
    within(a, b) && within(b, a)
}

fn within(path: &Path, root: &Path) -> bool {
    // Windows canonical paths can differ in drive/path case; compare whole
    // components, never a textual prefix ("lib.library2" is not inside lib).
    let mut components = path.components();
    root.components().all(|part| {
        components.next().is_some_and(|next| {
            if cfg!(windows) {
                next.as_os_str().eq_ignore_ascii_case(part.as_os_str())
            } else {
                next == part
            }
        })
    })
}

fn valid_item_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn verify(original: &mut impl Read, expected: &str) -> Result<(), String> {
    let mut sink = Sha256::new();
    io::copy(original, &mut sink).map_err(|e| format!("Eagle ORIGINAL_UNAVAILABLE: {e}"))?;
    if format!("{:x}", sink.finalize()) != expected {
        return Err("Eagle FINGERPRINT_MISMATCH: original SHA-256".into());
    }
    Ok(())
}

fn poll<T>(mut read: impl FnMut() -> Result<Option<T>, String>) -> Result<T, String> {
    let deadline = Instant::now()
        + if cfg!(test) {
            Duration::from_millis(60)
        } else {
            Duration::from_secs(4)
        };
    loop {
        if let Some(verified) = read()? {
            return Ok(verified);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("readback visibility timed out".into());
        }
        thread::sleep(remaining.min(Duration::from_millis(200)));
    }
}
