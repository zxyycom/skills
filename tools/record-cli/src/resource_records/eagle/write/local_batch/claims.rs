//! Per-key OS locks span media work; durable receipts survive any local commit failure.
use super::{Candidate, Failure, LocalIndex, LocalSnapshot, Media, Registration, plan::Step};
use crate::resource_records::eagle::write::{
    digest_value,
    local_index::{atomic_write, lock_handle, read_file},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File, TryLockError},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct Claims(BTreeMap<usize, Claim>);

struct Claim {
    _held: File,
    path: PathBuf,
    receipt: Receipt,
    // Evidence for this invocation. A durable item ID can come from Add alone.
    original_verified: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Receipt {
    library_id: String,
    registration_key: String,
    reference: String,
    filename: String,
    sha256: String,
    request_hash: Option<String>,
    state: ImportState,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum ImportState {
    Prepared,
    Unknown,
    Confirmed { item_id: String },
}

impl Claims {
    pub(super) fn acquire(&mut self, index: &LocalIndex, plan: &Candidate) -> Result<(), Failure> {
        for (i, step) in plan.steps.iter().enumerate() {
            if let Some(reg) = &step.import {
                let claim =
                    Claim::open(index, reg, step.old_pending).map_err(|reason| Failure {
                        position: i,
                        reason,
                    })?;
                self.0.insert(i, claim);
            }
        }
        Ok(())
    }

    pub(super) fn item(
        &self,
        i: usize,
        registration: &Registration,
    ) -> Result<Option<&str>, String> {
        let Some(claim) = self.0.get(&i) else {
            return Ok(None);
        };
        claim.receipt.check(registration)?;
        match &claim.receipt.state {
            ImportState::Confirmed { item_id } => Ok(Some(item_id)),
            _ => Ok(None),
        }
    }

    pub(super) fn evidence(&self, i: usize) -> Value {
        let mut result = json!({"localCommitted":false,"indexPublished":false});
        if let Some(claim) = self.0.get(&i) {
            match &claim.receipt.state {
                ImportState::Prepared => return result,
                ImportState::Unknown => result["importStatus"] = json!("unknown"),
                ImportState::Confirmed { item_id } => {
                    result["importStatus"] = json!("confirmed");
                    result["itemId"] = json!(item_id);
                    result["originalVerified"] = json!(claim.original_verified);
                }
            }
            result["registrationKey"] = json!(claim.receipt.registration_key);
            result["observedRef"] = json!(claim.receipt.reference);
            result["filename"] = json!(claim.receipt.filename);
            result["sha256"] = json!(claim.receipt.sha256);
        }
        result
    }

    pub(super) fn committed_import(&self, i: usize) -> Option<Value> {
        let claim = self.0.get(&i)?;
        let ImportState::Confirmed { item_id } = &claim.receipt.state else {
            return None;
        };
        Some(
            json!({"itemId":item_id,"filename":claim.receipt.filename,"sha256":claim.receipt.sha256,
            "registrationKey":claim.receipt.registration_key,"observedRef":claim.receipt.reference}),
        )
    }

    pub(super) fn perform(&mut self, steps: &[Step], media: &impl Media) -> Result<(), Failure> {
        for (i, step) in steps.iter().enumerate() {
            let at = |reason| Failure {
                position: i,
                reason,
            };
            if !step.media_facts.is_empty() {
                media.verify(&step.media_facts).map_err(at)?;
            }
            if let Some(binding) = &step.indexed {
                media.verify_existing(binding).map_err(at)?;
            }
            if let Some(reg) = &step.import {
                self.0
                    .get_mut(&i)
                    .expect("claim acquired")
                    .reconcile_or_import(reg, media)
                    .map_err(at)?;
            }
        }
        Ok(())
    }
}

impl Claim {
    fn open(index: &LocalIndex, reg: &Registration, old_pending: bool) -> Result<Self, String> {
        let (lock, path) = claim_paths(index, &reg.key)?;
        let held = lock_handle(&lock)?;
        try_claim(&held)?;
        let prior = read_receipt(&path, index)?;
        let (receipt, changed) = Receipt::for_import(prior, index.library_id(), reg, old_pending)?;
        let claim = Self {
            _held: held,
            path,
            receipt,
            original_verified: false,
        };
        if changed {
            claim.persist()?;
        }
        Ok(claim)
    }

    fn reconcile_or_import(
        &mut self,
        reg: &Registration,
        media: &impl Media,
    ) -> Result<(), String> {
        let pending = !matches!(self.receipt.state, ImportState::Prepared);
        // An auto allocation can move before the final local commit; use the
        // reference present at the time of the original attempt for readback.
        let mut attempted = reg.clone();
        attempted.reference.clone_from(&self.receipt.reference);
        if let ImportState::Confirmed { item_id } = &self.receipt.state {
            media.verify_confirmed(item_id, &attempted)?;
            self.original_verified = true;
            return Ok(());
        }
        match media.discover(&attempted, pending)? {
            Some(id) => self.confirm(id, true),
            None if pending => Err(
                "Eagle IMPORT_UNCONFIRMED: no uniquely verified prior import; do not reimport"
                    .into(),
            ),
            None => {
                let id = self.send_add(&attempted, media)?;
                self.confirm(id, false)
            }
        }
    }

    fn send_add(&mut self, reg: &Registration, media: &impl Media) -> Result<String, String> {
        self.receipt.state = ImportState::Unknown;
        if let Err(error) = self.persist() {
            // The write-ahead guard failed; Add has not been attempted.
            self.receipt.state = ImportState::Prepared;
            return Err(error);
        }
        media.import(reg)
    }

    fn confirm(&mut self, item_id: String, original_verified: bool) -> Result<(), String> {
        if !crate::resource_records::eagle::valid_item_id(&item_id) {
            return Err("Eagle IMPORT_UNCONFIRMED: invalid Eagle item ID".into());
        }
        // The item ID is observable even if writing its receipt fails.
        // The prior on-disk Unknown still requires reconciliation on retry.
        self.receipt.state = ImportState::Confirmed { item_id };
        self.original_verified = original_verified;
        self.persist()
    }

    fn persist(&self) -> Result<(), String> {
        let bytes = serde_json::to_vec(&self.receipt).map_err(|e| e.to_string())?;
        atomic_write(&self.path, &bytes)
    }
}

impl Receipt {
    fn for_import(
        prior: Option<Self>,
        library_id: &str,
        reg: &Registration,
        old_pending: bool,
    ) -> Result<(Self, bool), String> {
        let (mut receipt, mut changed) = match prior {
            Some(receipt) => {
                receipt.check(reg)?;
                (receipt, false)
            }
            None => (
                Self {
                    library_id: library_id.to_owned(),
                    registration_key: reg.key.clone(),
                    reference: reg.reference.clone(),
                    filename: reg.filename.clone(),
                    sha256: reg.sha256.clone(),
                    request_hash: reg.request_hash.clone(),
                    state: ImportState::Prepared,
                },
                true,
            ),
        };
        // Only a prepared receipt can adopt a newly allocated reference.
        // A matching legacy intent may already have attempted the Add.
        if matches!(receipt.state, ImportState::Prepared) {
            if receipt.reference != reg.reference {
                receipt.reference.clone_from(&reg.reference);
                changed = true;
            }
            if old_pending {
                receipt.state = ImportState::Unknown;
                changed = true;
            }
        }
        Ok((receipt, changed))
    }

    fn check(&self, reg: &Registration) -> Result<(), String> {
        if self.registration_key != reg.key
            || self.filename != reg.filename
            || self.sha256 != reg.sha256
            || self.request_hash != reg.request_hash
            || (self.request_hash.is_none() && self.reference != reg.reference)
        {
            return Err(
                "Eagle REQUEST_CONFLICT: registration key used with different parameters or source"
                    .into(),
            );
        }
        Ok(())
    }

    fn is_unsettled(&self, committed: &HashSet<ImportIdentity<'_>>) -> bool {
        match &self.state {
            ImportState::Prepared => false,
            ImportState::Unknown => true,
            ImportState::Confirmed { item_id } => !committed.contains(&ImportIdentity {
                key: &self.registration_key,
                item_id,
                sha256: &self.sha256,
                filename: &self.filename,
            }),
        }
    }
}

#[derive(PartialEq, Eq, Hash)]
struct ImportIdentity<'a> {
    key: &'a str,
    item_id: &'a str,
    sha256: &'a str,
    filename: &'a str,
}

impl<'a> ImportIdentity<'a> {
    fn from_file(file: &'a Value) -> Option<Self> {
        Some(Self {
            key: file["registrationKey"].as_str()?,
            item_id: file["objectId"].as_str()?,
            sha256: file["sha256"].as_str()?,
            filename: file["filename"].as_str()?,
        })
    }
}

fn claim_paths(index: &LocalIndex, key: &str) -> Result<(PathBuf, PathBuf), String> {
    let hash = digest_value(&key)?;
    let prefix = format!("import-{hash}");
    Ok((
        index.sidecar(&format!("{prefix}.lock")),
        index.sidecar(&format!("{prefix}.json")),
    ))
}

fn try_claim(file: &File) -> Result<(), String> {
    match file.try_lock() {
        Ok(()) => Ok(()),
        Err(TryLockError::WouldBlock) => {
            Err("Eagle IMPORT_IN_PROGRESS: registration key already in use".into())
        }
        Err(TryLockError::Error(e)) => Err(format!("Eagle import key lock: {e}")),
    }
}

fn read_receipt(path: &Path, index: &LocalIndex) -> Result<Option<Receipt>, String> {
    read_file(path, 128 * 1024)?
        .map(|bytes| {
            let row: Receipt = serde_json::from_slice(&bytes)
                .map_err(|e| format!("Eagle INVALID_IMPORT_RECEIPT: {e}"))?;
            if row.library_id != index.library_id() {
                return Err("Eagle WRONG_LIBRARY: import receipt library ID".into());
            }
            Ok(row)
        })
        .transpose()
}

pub(super) fn check_no_other_claim(index: &LocalIndex, key: &str) -> Result<(), String> {
    let (_, path) = claim_paths(index, key)?;
    if read_receipt(&path, index)?.is_some() {
        return Err(
            "Eagle REQUEST_CONFLICT: an earlier registration with the same key had a source".into(),
        );
    }
    Ok(())
}

pub(in crate::resource_records::eagle::write) fn has_unsettled_imports(
    index: &LocalIndex,
    current: Option<&LocalSnapshot>,
) -> Result<bool, String> {
    if current.is_some_and(|snapshot| {
        snapshot.manifest["pendingImports"]
            .as_object()
            .is_some_and(|m| !m.is_empty())
    }) {
        return Ok(true);
    }
    use crate::resource_records::eagle::projection::{array, files};
    let committed = current
        .into_iter()
        .flat_map(|snapshot| array(&snapshot.manifest, "resources"))
        .flat_map(files)
        .filter_map(ImportIdentity::from_file)
        .collect();
    let prefix = index.sidecar("import-");
    let prefix = prefix
        .file_name()
        .expect("sidecar has filename")
        .to_string_lossy();
    for entry in fs::read_dir(index.stage_root()).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if is_receipt_name(&entry.file_name(), &prefix)
            && entry_unsettled(index, &committed, &entry.path())?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_receipt_name(name: &std::ffi::OsStr, prefix: &str) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    #[cfg(windows)]
    let (name, prefix) = (name.to_lowercase(), prefix.to_lowercase());
    name.strip_prefix(&*prefix)
        .and_then(|suffix| suffix.strip_suffix(".json"))
        .is_some_and(crate::resource_records::byte_copy::valid_sha256)
}

fn entry_unsettled(
    index: &LocalIndex,
    committed: &HashSet<ImportIdentity<'_>>,
    path: &Path,
) -> Result<bool, String> {
    let held = lock_handle(&path.with_extension("lock"))?;
    match held.try_lock() {
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(e)) => Err(format!("Eagle import key lock: {e}")),
        Ok(()) => Ok(read_receipt(path, index)?.is_some_and(|row| row.is_unsettled(committed))),
    }
}
