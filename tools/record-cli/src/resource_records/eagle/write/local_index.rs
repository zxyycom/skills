//! Authoritative Eagle manifest on disk. Neither binding nor locking opens Eagle.
mod paths;

use super::{index, project_manifest, sha};
use crate::resource_records::projection::{MemberTarget, Object, ReadAdapter, Snapshot};
pub(in crate::resource_records) use paths::under as within_library;
use serde::Serialize;
use serde_json::Value;
use std::{
    fs::{File, TryLockError},
    io::{Read, Write},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

const BODY_LIMIT: usize = 1000;
const LOCAL_INDEX_REQUIRED: &str =
    "Eagle LOCAL_INDEX_REQUIRED: no local main JSON; use explicit restore";

pub(in crate::resource_records) struct LocalIndex {
    path: PathBuf,
    library: PathBuf,
    library_id: String,
}

pub(in crate::resource_records) struct LocalSnapshot {
    pub bytes: Vec<u8>,
    pub manifest: Value,
    pub projection: Snapshot,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::resource_records) struct BodyViolation {
    #[serde(rename = "ref")]
    pub reference: String,
    pub length: usize,
    pub limit: usize,
}

impl std::fmt::Display for BodyViolation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: body has {} Unicode code points (limit {})",
            self.reference, self.length, self.limit
        )
    }
}

impl LocalIndex {
    pub fn bind(library: &Path, library_id: &str, path: &Path) -> Result<Self, String> {
        let library = super::library_binding(library)?;
        let path = paths::absolute(path, "Eagle --index-path")?;
        if !crate::resource_records::projection::component(library_id) {
            return Err("Eagle INVALID_ARGUMENT: invalid logical library ID".into());
        }
        let parent = path.parent().ok_or("Eagle --index-path requires a file")?;
        let name = path
            .file_name()
            .ok_or("Eagle --index-path requires a file")?;
        let parent = paths::outside_directory(parent, &library)?;
        let path = parent.join(name);
        Ok(Self {
            path,
            library,
            library_id: library_id.into(),
        })
    }

    pub fn library_path(&self) -> &Path {
        &self.library
    }

    pub fn library_id(&self) -> &str {
        &self.library_id
    }

    pub fn read(&self) -> Result<Option<LocalSnapshot>, String> {
        read_file(&self.path, index::MAX_INDEX)?
            .map(|bytes| self.decode(bytes))
            .transpose()
    }

    pub fn require(&self) -> Result<LocalSnapshot, String> {
        self.read()?.ok_or_else(|| LOCAL_INDEX_REQUIRED.into())
    }

    /// The local JSON is the plain v2 manifest, not the fixed Eagle envelope.
    /// `revision` always digests exactly these bytes, including whitespace.
    pub fn decode(&self, bytes: Vec<u8>) -> Result<LocalSnapshot, String> {
        if bytes.len() as u64 > index::MAX_INDEX {
            return Err("Eagle INDEX_CAPACITY: local index exceeds size limit".into());
        }
        let manifest: Value = serde_json::from_slice(&bytes)
            .map_err(|e| format!("Eagle INVALID_INDEX: main JSON: {e}"))?;
        if manifest["libraryId"] != self.library_id {
            return Err(
                "Eagle WRONG_LIBRARY: local main JSON library ID differs from the binding".into(),
            );
        }
        if manifest["schemaVersion"] != 2 || !manifest["relations"].is_array() {
            return Err("Eagle INVALID_INDEX: local main JSON must be a v2 Eagle manifest".into());
        }
        index::validate_manifest(&manifest)?;
        if super::projection::resources(&manifest)?
            .iter()
            .flat_map(super::projection::files)
            .any(|file| {
                file["objectId"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("RR-UNBOUND-"))
            })
        {
            return Err("Eagle INVALID_INDEX: unresolved local media binding".into());
        }
        let projection = project_manifest(&manifest, &self.library_id, &sha(&bytes))?;
        Ok(LocalSnapshot {
            bytes,
            manifest,
            projection,
        })
    }

    pub fn edit(&self) -> Result<EditLock<'_>, String> {
        let path = self.sidecar("edit.lock");
        let handle = lock_handle(&path)?;
        for attempt in 0..=6 {
            match handle.try_lock() {
                Ok(()) => {
                    return Ok(EditLock {
                        index: self,
                        _handle: handle,
                    });
                }
                Err(TryLockError::WouldBlock) if attempt < 6 => {
                    thread::sleep(Duration::from_millis(500))
                }
                Err(TryLockError::WouldBlock) => {
                    return Err(
                        "Eagle EDIT_BUSY: local edit lock still held after 6 retries".into(),
                    );
                }
                Err(TryLockError::Error(e)) => return Err(format!("Eagle local edit lock: {e}")),
            }
        }
        unreachable!("the last lock attempt always returns")
    }

    pub(in crate::resource_records) fn sidecar(&self, suffix: &str) -> PathBuf {
        let mut name = self.path.file_name().expect("bound filename").to_owned();
        name.push(".rr-");
        name.push(suffix);
        self.path.with_file_name(name)
    }

    pub(super) fn stage_root(&self) -> &Path {
        self.path.parent().expect("bound parent")
    }

    pub fn body_violations(manifest: &Value) -> Vec<BodyViolation> {
        versions(manifest)
            .filter_map(|(reference, version)| body_violation(reference, version))
            .collect()
    }
}

pub(in crate::resource_records) struct LocalRead<'a> {
    pub index: &'a LocalIndex,
    use_media: bool,
    pinned: std::cell::RefCell<Option<(String, Value)>>,
}

impl<'a> LocalRead<'a> {
    pub fn new(index: &'a LocalIndex, use_media: bool) -> Self {
        Self {
            index,
            use_media,
            pinned: Default::default(),
        }
    }
}

impl ReadAdapter for LocalRead<'_> {
    fn current(&self) -> Result<Snapshot, String> {
        let local = self.index.require()?;
        self.pinned
            .replace(Some((local.projection.revision.clone(), local.manifest)));
        Ok(local.projection)
    }

    fn detail(&self, snapshot: &Snapshot, id: &str) -> Result<Value, String> {
        let pinned = self.pinned.borrow();
        let (_, manifest) = pinned
            .as_ref()
            .filter(|(revision, _)| {
                *revision == snapshot.revision && snapshot.library_id == self.index.library_id()
            })
            .ok_or("Eagle STALE_INDEX: detail requires the pinned local snapshot")?;
        super::projection::local_detail(manifest, snapshot, id)
    }

    fn verify_fetch(&self, snapshot: &Snapshot, _id: &str) -> Result<(), String> {
        if snapshot.library_id != self.index.library_id()
            || self
                .pinned
                .borrow()
                .as_ref()
                .is_none_or(|(revision, _)| revision != &snapshot.revision)
        {
            return Err("Eagle STALE_INDEX: fetch requires the pinned local snapshot".into());
        }
        Ok(())
    }

    fn open_object(&self, snapshot: &Snapshot, object: &Object) -> Result<Box<dyn Read>, String> {
        if !self.use_media {
            return Err("Eagle media transport is unavailable for this query".into());
        }
        self.verify_fetch(snapshot, "")?;
        let matches =
            |other: &Object| other.locator == object.locator && other.sha256 == object.sha256;
        if !snapshot.records.iter().flat_map(|record| &record.versions).any(|version| {
            version.file.as_ref().is_some_and(matches) || version.members.iter().any(|member| matches!(&member.target, MemberTarget::Object(other) if matches(other)))
        }) {
            return Err("Eagle INVALID_OBJECT: original was not bound by the pinned local snapshot".into());
        }
        Ok(Box::new(
            self.index.open_media()?.open_original(&object.locator)?,
        ))
    }
}

impl LocalIndex {
    pub fn open_media(&self) -> Result<super::Eagle, String> {
        super::Eagle::build(&self.library, &self.library_id, Box::new(super::Loopback))
    }
}

pub(in crate::resource_records) struct EditLock<'a> {
    index: &'a LocalIndex,
    _handle: File,
}

impl EditLock<'_> {
    pub fn require(&self) -> Result<LocalSnapshot, String> {
        self.read()?.ok_or_else(|| LOCAL_INDEX_REQUIRED.into())
    }

    pub fn has_unsettled_imports(&self, current: Option<&LocalSnapshot>) -> Result<bool, String> {
        super::local_batch::has_unsettled_imports(self.index, current)
    }

    pub fn read(&self) -> Result<Option<LocalSnapshot>, String> {
        let result = self.index.read()?;
        if let Some(snapshot) = &result {
            self.check_high_water(&snapshot.manifest)?;
        }
        Ok(result)
    }

    pub fn check_high_water(&self, manifest: &Value) -> Result<(), String> {
        self.index.check_high_water(manifest)
    }

    /// Publish one complete manifest. Call under the same lock as the final
    /// revalidation. Restore may use `write_bytes` to preserve exact bytes.
    pub fn write(&self, manifest: &Value) -> Result<LocalSnapshot, String> {
        let mut bytes = serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        self.write_bytes(bytes)
    }

    pub fn write_bytes(&self, bytes: Vec<u8>) -> Result<LocalSnapshot, String> {
        let result = self.index.decode(bytes)?;
        self.check_high_water(&result.manifest)?;
        if let Some(prior) = self.index.read()?
            && result.manifest["idHighWater"].as_u64() < prior.manifest["idHighWater"].as_u64()
        {
            return Err(
                "Eagle ID_HIGH_WATER_ROLLBACK: candidate would decrease the local high-water mark"
                    .into(),
            );
        }
        atomic_write(&self.index.path, &result.bytes)?;
        Ok(result)
    }

    /// Publication/recovery can provide independently observed same-target
    /// evidence. Do not record an uncommitted local allocation as observed.
    pub fn record_seen_high_water(&self, observed: u64) -> Result<(), String> {
        let path = self.index.sidecar("seen.json");
        if self
            .index
            .seen_high_water()?
            .is_some_and(|known| known >= observed)
        {
            return Ok(());
        }
        let bytes = serde_json::to_vec(
            &serde_json::json!({"libraryId": self.index.library_id, "idHighWater": observed}),
        )
        .map_err(|e| e.to_string())?;
        atomic_write(&path, &bytes)
    }
}

impl LocalIndex {
    fn seen_high_water(&self) -> Result<Option<u64>, String> {
        read_file(&self.sidecar("seen.json"), 64 * 1024)?
            .map(|bytes| {
                let seen: Value = serde_json::from_slice(&bytes).map_err(
                    |_| "Eagle INVALID_INDEX: malformed independent high-water evidence",
                )?;
                if seen["libraryId"] != self.library_id {
                    return Err("Eagle WRONG_LIBRARY: high-water evidence library ID".into());
                }
                seen["idHighWater"].as_u64().ok_or_else(|| {
                    "Eagle INVALID_INDEX: malformed independent high-water evidence".into()
                })
            })
            .transpose()
    }

    pub(super) fn check_high_water(&self, manifest: &Value) -> Result<(), String> {
        let current = manifest["idHighWater"]
            .as_u64()
            .ok_or("Eagle INVALID_INDEX: idHighWater")?;
        if let Some(known) = self.seen_high_water()?.filter(|known| *known > current) {
            return Err(format!(
                "Eagle ID_HIGH_WATER_ROLLBACK: index has {current}, independently observed {known}"
            ));
        }
        Ok(())
    }
}

pub(super) fn versions(manifest: &Value) -> impl Iterator<Item = (String, &Value)> {
    super::projection::array(manifest, "resources")
        .iter()
        .flat_map(|record| {
            super::projection::array(record, "versions")
                .iter()
                .map(|version| {
                    (
                        format!(
                            "{}@{}",
                            record["id"].as_str().unwrap_or_default(),
                            version["id"].as_str().unwrap_or_default()
                        ),
                        version,
                    )
                })
        })
}

pub(super) fn body_violation(reference: String, version: &Value) -> Option<BodyViolation> {
    let length = version["snapshot"]["body"].as_str()?.chars().count();
    (length > BODY_LIMIT).then_some(BodyViolation {
        reference,
        length,
        limit: BODY_LIMIT,
    })
}

pub(super) fn read_file(path: &Path, limit: u64) -> Result<Option<Vec<u8>>, String> {
    let Some(file) = paths::open_regular(path, false)? else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Eagle local file: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err("Eagle local file exceeds size limit".into());
    }
    Ok(Some(bytes))
}

pub(super) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    drop(paths::open_regular(path, false)?);
    let parent = path.parent().ok_or("Eagle local file has no parent")?;
    let mut temp =
        tempfile::NamedTempFile::new_in(parent).map_err(|e| format!("Eagle local staging: {e}"))?;
    temp.write_all(bytes)
        .and_then(|()| temp.as_file().sync_all())
        .map_err(|e| format!("Eagle local staging: {e}"))?;
    temp.persist(path)
        .map_err(|e| format!("Eagle local atomic commit: {e}"))?;
    Ok(())
}

pub(super) fn lock_handle(path: &Path) -> Result<File, String> {
    paths::open_regular(path, true)?.ok_or_else(|| "Eagle local lock file is unavailable".into())
}
