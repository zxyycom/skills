//! Eagle V4 resource library adapter. Eagle owns all library writes.

mod http;
mod index;
mod projection;
mod service;
pub(super) mod write;

#[cfg(all(test, windows))]
pub(super) use http::set_native_fixture_port;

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
const REGISTRATION_PREFIX: &str = "rr-registration-";
const RECORD_TAG: &str = "resource-next-record-v1";
const HEAD_TAG: &str = "resource-records-current-v1";
const REVISION_TAG: &str = "resource-records-revision-v1";
const RECORD_FORMAT: &str = "resource-next-eagle-record-v1";
const SNAPSHOT_FORMAT: &str = "resource-next-snapshot-v1";

fn is_registration_tag(tag: &str) -> bool {
    tag.get(..REGISTRATION_PREFIX.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(REGISTRATION_PREFIX))
}

fn registration_marker(key: &str) -> String {
    format!("{REGISTRATION_PREFIX}{}", sha(key.as_bytes()))
}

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
    #[cfg(test)]
    fixed_trial_seed: Option<String>,
    #[cfg(test)]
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
        index::reject_trial_mailbox()?;
        let mut eagle = Self::build(library, library_id, Box::new(Loopback))?;
        eagle.fixed_index_id = fixed;
        Ok(eagle)
    }

    #[cfg(test)]
    fn with_transport(
        library: &Path,
        library_id: &str,
        transport: Box<dyn Transport>,
    ) -> Result<Self, String> {
        let eagle = Self::build(library, library_id, transport)?;
        eagle.check_path()?;
        Ok(eagle)
    }

    fn build(
        library: &Path,
        library_id: &str,
        transport: Box<dyn Transport>,
    ) -> Result<Self, String> {
        if library_id.trim().is_empty() {
            return Err("Eagle INVALID_ARGUMENT: missing library ID".into());
        }
        let library = library_binding(library)?;
        Ok(Self {
            library,
            library_id: library_id.into(),
            transport,
            index_cache: None,
            fixed_index_id: None,
            fixed_trial: false,
            #[cfg(test)]
            fixed_trial_seed: None,
            #[cfg(test)]
            fixed_writer: RefCell::new(None),
            fixed_attempt: None,
            #[cfg(test)]
            fixture_cache_home: None,
            read_snapshot: RefCell::new(None),
        })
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
        if library_identity(&info.library_path)? != library_identity(&self.library)? {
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

    // Eagle SDK owns original lookup; no path from item metadata is consumed here.
    fn open_original(&self, id: &str) -> Result<http::Original, String> {
        if !valid_item_id(id) {
            return Err("Eagle INVALID_OBJECT: invalid item ID".into());
        }
        self.transport.original(&self.library, id)
    }

    fn read_original_bytes(&self, id: &str, limit: u64) -> Result<Vec<u8>, String> {
        let mut original = self.open_original(id)?;
        if original.length > limit {
            return Err("Eagle INVALID_INDEX: original exceeds size limit".into());
        }
        let mut bytes = Vec::new();
        original
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Eagle ORIGINAL_UNAVAILABLE: {e}"))?;
        Ok(bytes)
    }

    fn verified_object(&self, id: &str, expected: &str) -> Result<String, String> {
        if !valid_hash(expected) {
            return Err("Eagle INVALID_OBJECT: invalid expected SHA-256".into());
        }
        let mut original = self.open_original(id)?;
        verify(&mut original, expected)?;
        Ok(original.basename)
    }
}

fn fixed_id_from_env() -> Result<Option<String>, String> {
    match std::env::var("RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID") {
        Ok(id) if valid_item_id(&id) => Ok(Some(id)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        _ => Err("Eagle INVALID_ARGUMENT: invalid RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID".into()),
    }
}

fn canonical(path: &Path, stage: &str) -> Result<PathBuf, String> {
    fs::canonicalize(path).map_err(|e| format!("Eagle {stage}: {e}"))
}

#[cfg(test)]
fn same_path(a: &Path, b: &Path) -> bool {
    within(a, b) && within(b, a)
}

pub(super) fn library_binding(path: &Path) -> Result<PathBuf, String> {
    use std::path::Component;
    const ERROR: &str =
        "Eagle INVALID_ARGUMENT: library must be an unambiguous absolute local path";
    let raw = path.to_str().ok_or(ERROR)?;
    let raw = if cfg!(windows) {
        raw.strip_prefix(r"\\?\").unwrap_or(raw)
    } else {
        raw
    };
    let path = Path::new(raw);
    if !path.is_absolute()
        || raw.chars().any(char::is_control)
        || path.components().any(|c| c == Component::ParentDir)
    {
        return Err(ERROR.into());
    }
    #[cfg(windows)]
    if !unambiguous_drive_path(path) {
        return Err(ERROR.into());
    }
    Ok(path.components().collect())
}

#[cfg(windows)]
fn unambiguous_drive_path(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    let mut parts = path.components();
    matches!(parts.next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        && parts.all(|p| match p {
            Component::Normal(s) => s.to_str().is_some_and(|s| {
                !s.contains([':', '~', '*', '?', '"', '<', '>', '|']) && !s.ends_with([' ', '.'])
            }),
            _ => true,
        })
}

// Offline identity is lexical: NTFS can keep separate Unicode spellings (or
// case variants) for directories. Normalize syntax, not directory names.
pub(super) fn library_identity(path: &Path) -> Result<String, String> {
    let binding = library_binding(path)?;
    let identity = binding
        .into_os_string()
        .into_string()
        .map_err(|_| "Eagle INVALID_ARGUMENT: library must be Unicode")?;
    let identity = if cfg!(windows) {
        // library_binding permits a Windows disk prefix only.
        format!("{}{}", identity[..1].to_ascii_uppercase(), &identity[1..])
    } else {
        identity
    };
    Ok(identity)
}

fn within(path: &Path, root: &Path) -> bool {
    // Windows canonical paths can differ in drive/path case; compare whole
    // components, never a textual prefix ("lib.library2" is not inside lib).
    #[cfg(windows)]
    let normalize = |p: &Path| {
        let name = p.to_string_lossy().replace('/', "\\").to_lowercase();
        PathBuf::from(name.strip_prefix(r"\\?\").unwrap_or(&name))
    };
    #[cfg(windows)]
    let (path, root) = (normalize(path), normalize(root));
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
