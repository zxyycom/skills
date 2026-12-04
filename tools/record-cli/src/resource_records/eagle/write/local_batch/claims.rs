//! Per-key OS locks span media work; durable receipts survive any local commit failure.
mod unsettled;

use super::{AddError, Candidate, Failure, LocalIndex, Media, Registration, plan::Step};
use crate::resource_records::eagle::write::{
    digest_value,
    local_index::{atomic_write, lock_handle, read_file},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::{File, TryLockError},
    path::{Path, PathBuf},
};
pub(in crate::resource_records::eagle::write) use unsettled::has_unsettled_imports;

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
        match media.import(reg) {
            Ok(item_id) => Ok(item_id),
            Err(AddError::Unknown(detail)) => Err(detail),
            Err(AddError::NotSent(detail)) => {
                self.receipt.state = ImportState::Prepared;
                if let Err(error) = self.persist() {
                    self.receipt.state = ImportState::Unknown;
                    return Err(format!(
                        "{detail}; could not durably restore the prepared import receipt: {error}; reconcile before retry"
                    ));
                }
                Err(detail)
            }
        }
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
