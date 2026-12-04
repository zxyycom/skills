//! The fixed target, not the selected main JSON pathname, owns this journal.
use super::{LocalIndex, Mark, Observed, Path, index, sha};
use crate::resource_records::eagle::write::local_index::{atomic_write, lock_handle, read_file};
use crate::resource_records::eagle::{library_identity, valid_hash, valid_item_id, within};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    fs::{File, TryLockError},
    path::PathBuf,
};

const STATE_LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Pending {
    pub candidate: Mark,
    expected_target_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub submitted: bool,
    // With submitted=false, absence means no response was durably recorded.
    pub unknown: Option<String>,
}

impl Pending {
    fn valid(&self) -> bool {
        (!self.submitted || self.unknown.is_none())
            && self.candidate.valid()
            && self
                .expected_target_sha256
                .as_deref()
                .is_none_or(valid_hash)
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct State {
    format: u8,
    library_id: String,
    item_id: String,
    confirmed: Option<Mark>,
    // Only while installing a verified successor over a known, unchanged main.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    restoring_from: Option<String>,
    history: Vec<History>,
    pending: Option<Pending>,
}

impl State {
    fn valid_evidence(&self) -> bool {
        self.restoring_from.as_deref().is_none_or(|prior| {
            valid_hash(prior) && self.confirmed.is_some() && self.pending.is_none()
        }) && self.confirmed.iter().all(Mark::valid)
            && self.history.iter().all(History::valid)
            && self.pending.iter().all(Pending::valid)
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct History {
    target_sha256: String,
    manifest_sha256: String,
}

impl History {
    fn valid(&self) -> bool {
        valid_hash(&self.target_sha256) && valid_hash(&self.manifest_sha256)
    }
}

pub(super) struct Journal {
    _qualification: File,
    receipt: PathBuf,
    stem: PathBuf,
    state: State,
}

impl Journal {
    pub fn open(local: &LocalIndex, item: &str) -> Result<Self, String> {
        // A single stable, per-user root, independent of --index-path and fetch caches.
        // It must already exist. No plugin settings or credentials are opened here.
        let variable = if cfg!(windows) {
            "LOCALAPPDATA"
        } else {
            "HOME"
        };
        let root = std::env::var_os(variable)
            .map(PathBuf::from)
            .ok_or("Eagle REPLICA_STATE: no user state directory")?;
        Self::in_root(local, item, &root)
    }

    pub(super) fn in_root(local: &LocalIndex, item: &str, root: &Path) -> Result<Self, String> {
        let stem = target_stem(root, local.library_path(), item)?;
        let qualification = lock_handle(&stem.with_extension("lock"))?;
        qualification.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => {
                "Eagle REPLICA_BUSY: another sync or restore holds this fixed target".into()
            }
            TryLockError::Error(error) => format!("Eagle REPLICA_LOCK: {error}"),
        })?;
        // Only resolve the outside directory after the no-follow lock open.
        // tempfile's Windows persist needs an extended absolute spelling for long candidates.
        let parent = root
            .canonicalize()
            .map_err(|e| format!("Eagle REPLICA_STATE: state directory: {e}"))?;
        if within(&parent, local.library_path()) {
            return Err(
                "Eagle REPLICA_STATE: resolved state directory is inside the library".into(),
            );
        }
        let stem = parent.join(stem.file_name().expect("generated journal name"));
        let receipt = stem.with_extension("receipt.json");
        let state = match read_file(&receipt, STATE_LIMIT).map_err(|error| {
            format!("Eagle REPLICA_STATE: reading publication receipt (limit {STATE_LIMIT} bytes): {error}")
        })? {
            Some(bytes) => decode(&bytes, local, item)?,
            None => State {
                format: 1,
                library_id: local.library_id().into(),
                item_id: item.into(),
                confirmed: None,
                restoring_from: None,
                history: vec![],
                pending: None,
            },
        };
        Ok(Self {
            _qualification: qualification,
            receipt,
            stem,
            state,
        })
    }

    pub fn item(&self) -> &str {
        &self.state.item_id
    }

    pub fn candidate(&self, digest: &str) -> PathBuf {
        self.stem.with_extension(format!("candidate-{digest}.json"))
    }

    pub fn confirmed(&self) -> Option<&Mark> {
        self.state.confirmed.as_ref()
    }

    pub fn restoring_from(&self) -> Option<&str> {
        self.state.restoring_from.as_deref()
    }

    pub fn check_publish(&self, local: &Mark, expected: Option<&str>) -> Result<(), String> {
        self.check_rollback(local)?;
        if let (Some(current), Some(expected)) = (self.confirmed(), expected)
            // An unchanged snapshot has no replacement target to guard.
            && current.manifest_sha256 != local.manifest_sha256
            && current.target_sha256 != expected
        {
            return Err("Eagle INDEX_CONFLICT: requested old Eagle digest differs from the confirmed replica; restore or investigate the target before publishing".into());
        }
        Ok(())
    }

    pub fn check_restore(&self, observed: &Observed) -> Result<(), String> {
        self.check_rollback(&observed.mark)?;
        if let Some(known) = self.confirmed()
            && observed.mark.target_sha256 != known.target_sha256
            && observed.parent.as_deref() != Some(&known.target_sha256)
        {
            return Err("Eagle INDEX_FORK: replica does not descend from the locally confirmed fixed snapshot; investigate before restoring".into());
        }
        Ok(())
    }

    fn check_rollback(&self, next: &Mark) -> Result<(), String> {
        let Some(known) = self.confirmed() else {
            return Ok(());
        };
        if known.high_water > next.high_water {
            return Err(format!(
                "Eagle ID_HIGH_WATER_ROLLBACK: index has {}, independently observed {}",
                next.high_water, known.high_water
            ));
        }
        if known.manifest_sha256 != next.manifest_sha256
            && self.state.history.iter().any(|past| {
                past.manifest_sha256 == next.manifest_sha256
                    || past.target_sha256 == next.target_sha256
            })
        {
            return Err(
                "Eagle STALE_INDEX: snapshot matches a superseded confirmed revision".into(),
            );
        }
        if !next.facts.extends(&known.facts) {
            return Err("Eagle INDEX_FORK: snapshot loses or rewrites confirmed version or registration identity".into());
        }
        Ok(())
    }

    pub fn pending(&self) -> Result<Option<Mark>, String> {
        let Some(pending) = &self.state.pending else {
            return Ok(None);
        };
        let bytes = read_file(
            &self.candidate(&pending.candidate.target_sha256),
            index::MAX_INDEX,
        )?
        .ok_or("Eagle REPLICA_STATE: pending publication is missing its candidate")?;
        if sha(&bytes) != pending.candidate.target_sha256 {
            return Err(
                "Eagle REPLICA_STATE: pending candidate digest mismatch; do not retry".into(),
            );
        }
        Ok(Some(pending.candidate.clone()))
    }

    pub fn pending_receipt(&self) -> Option<&Pending> {
        self.state.pending.as_ref()
    }

    pub fn stage(
        &mut self,
        candidate: &Mark,
        bytes: &[u8],
        expected: Option<&str>,
    ) -> Result<PathBuf, String> {
        if self.state.pending.is_some() {
            return Err("Eagle REPLICA_STATE: cannot overwrite a pending publication".into());
        }
        let path = self.candidate(&candidate.target_sha256);
        let mut next = self.state.clone();
        next.pending = Some(Pending {
            candidate: candidate.clone(),
            expected_target_sha256: expected.map(str::to_owned),
            submitted: false,
            unknown: None,
        });
        let receipt = encode_state(&next)?;
        // Also validate the post-confirm state has capacity before invoking the SDK.
        encode_state(&self.confirmed_state(candidate.clone()))?;
        atomic_write(&path, bytes)?;
        self.persist_encoded(next, &receipt)?;
        Ok(path)
    }

    pub fn clear_pending(&mut self) -> Result<(), String> {
        let mut next = self.state.clone();
        next.pending = None;
        self.persist(next)
    }

    pub fn record_unknown(&mut self, detail: String) -> Result<(), String> {
        let mut next = self.state.clone();
        next.pending
            .as_mut()
            .ok_or("Eagle REPLICA_STATE: no pending publication")?
            .unknown = Some(detail);
        self.persist(next)
    }

    pub fn record_submitted(&mut self) -> Result<(), String> {
        let mut next = self.state.clone();
        next.pending
            .as_mut()
            .ok_or("Eagle REPLICA_STATE: no pending publication")?
            .submitted = true;
        self.persist(next)
    }

    pub fn confirm(&mut self, mark: Mark) -> Result<(), String> {
        self.persist(self.confirmed_state(mark))
    }

    pub fn begin_restore(&mut self, mark: Mark, previous: Option<&str>) -> Result<(), String> {
        let mut next = self.confirmed_state(mark);
        next.restoring_from = previous.map(str::to_owned);
        self.persist(next)
    }

    pub fn finish_restore(&mut self) -> Result<(), String> {
        if self.restoring_from().is_some() {
            let mut next = self.state.clone();
            next.restoring_from = None;
            self.persist(next)?;
        }
        Ok(())
    }

    fn confirmed_state(&self, mark: Mark) -> State {
        let mut next = self.state.clone();
        if let Some(old) = next.confirmed.replace(mark)
            && Some(old.target_sha256.as_str())
                != next.confirmed.as_ref().map(|m| m.target_sha256.as_str())
        {
            next.history.push(History {
                target_sha256: old.target_sha256,
                manifest_sha256: old.manifest_sha256,
            });
        }
        next.pending = None;
        next
    }

    fn persist(&mut self, state: State) -> Result<(), String> {
        let bytes = encode_state(&state)?;
        self.persist_encoded(state, &bytes)
    }

    fn persist_encoded(&mut self, state: State, bytes: &[u8]) -> Result<(), String> {
        atomic_write(&self.receipt, bytes)?;
        self.state = state;
        Ok(())
    }
}

fn target_stem(root: &Path, library: &Path, item: &str) -> Result<PathBuf, String> {
    if !root.is_absolute()
        || !valid_item_id(item)
        || root
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        || within(root, library)
    {
        return Err("Eagle REPLICA_STATE: invalid state directory or fixed item binding".into());
    }
    let key = library_identity(library)?;
    Ok(root.join(format!(
        ".resource-records-replica-{}",
        sha(json!([key, item]).to_string().as_bytes())
    )))
}

fn encode_state(state: &State) -> Result<Vec<u8>, String> {
    let bytes = serde_json::to_vec(state).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > STATE_LIMIT {
        return Err(format!(
            "Eagle REPLICA_STATE: publication evidence requires {} bytes (limit {STATE_LIMIT} bytes)",
            bytes.len()
        ));
    }
    Ok(bytes)
}

pub(super) fn remove_candidate(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!(
            "Eagle REPLICA_STATE: resolved candidate cleanup: {e}"
        )),
    }
}

fn decode(bytes: &[u8], local: &LocalIndex, item: &str) -> Result<State, String> {
    let state: State =
        serde_json::from_slice(bytes).map_err(|_| "Eagle REPLICA_STATE: malformed receipt")?;
    if state.format != 1
        || state.library_id != local.library_id()
        || state.item_id != item
        || !state.valid_evidence()
    {
        return Err("Eagle REPLICA_STATE: invalid receipt or target identity mismatch".into());
    }
    Ok(state)
}
