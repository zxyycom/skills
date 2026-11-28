//! Close one unreceipted Eagle registration using fresh, read-only plan evidence.
mod disk;
mod proof;

pub(super) use disk::open_file;
use disk::parse;

use super::{Event, Observation, Recovery, StoppedObservation, Writer, replay};
use crate::resource_records::batch::{ItemStatus, Target, WriteAdapter, registration::Identity};
use proof::{CurrentEvidence, checked_evidence};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const UNBOUND_V1: &str =
    "old journal lacks a trusted recovery directory binding; do not confirm or replay";

pub(in crate::resource_records) struct ConfirmationAuthorization<'a> {
    pub value: &'a str,
    pub operator: &'a str,
    pub reason: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::resource_records) struct Confirmation {
    mode: &'static str,
    confirmed: bool,
    confirmable: bool,
    journal: PathBuf,
    journal_sha256: String,
    operation: usize,
    #[serde(flatten)]
    proof: Option<Verification>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
    historical_status: ItemStatus,
    receipt_recorded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    observed_at_stop: Option<StoppedObservation>,
    not_executed_operations: Vec<usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Verification {
    confirmation_value: String,
    current_evidence: CurrentEvidence,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::resource_records::batch) struct ConfirmationRecord {
    journal_sha256: String,
    confirmation_value: String,
    operator: String,
    reason: String,
    confirmed_at_unix_seconds: u64,
    current_evidence: CurrentEvidence,
}

pub(in crate::resource_records) fn inspect_confirmation(
    target: &Target,
    journal: &Path,
    index: usize,
    adapter: &mut dyn WriteAdapter,
) -> Result<Confirmation, String> {
    let recovery = bind(target, adapter)?;
    let path = recovery.confirmation_path(journal)?;
    recovery.require_no_writer()?;
    let scope = Scope {
        recovery: &recovery,
        path: &path,
        index,
    };
    let mut journal = OpenJournal::load(&scope, false)?;
    let result = journal.observe(&scope, adapter)?;
    journal.ensure_unchanged(&scope)?;
    recovery.require_no_writer()?;
    Ok(result)
}

pub(in crate::resource_records) fn confirm_current_state(
    target: &Target,
    journal: &Path,
    index: usize,
    authorization: ConfirmationAuthorization<'_>,
    adapter: &mut dyn WriteAdapter,
) -> Result<Confirmation, String> {
    if !valid_audit(authorization.operator, authorization.reason) {
        return Err("confirmation requires nonempty operator and reason".into());
    }
    let recovery = bind(target, adapter)?;
    let path = recovery.confirmation_path(journal)?;
    let lock = recovery
        .lock()?
        .ok_or("writer lock exists; confirmation refused")?;
    let scope = Scope {
        recovery: &recovery,
        path: &path,
        index,
    };
    let result = confirm_locked(&scope, authorization, adapter);
    match (result, lock.release()) {
        (result, Ok(())) => result,
        (Ok(_), Err(error)) => Err(format!(
            "confirmation persisted but writer lock release failed: {error}"
        )),
        (Err(reason), Err(error)) => Err(format!("{reason}; writer lock release failed: {error}")),
    }
}

fn confirm_locked(
    scope: &Scope<'_>,
    authorization: ConfirmationAuthorization<'_>,
    adapter: &mut dyn WriteAdapter,
) -> Result<Confirmation, String> {
    let mut journal = OpenJournal::load(scope, true)?;
    let mut result = journal.observe(scope, adapter)?;
    let proof = result.proof.as_ref().ok_or(UNBOUND_V1)?;
    if proof.confirmation_value != authorization.value {
        return Err(
            "confirmation value is stale or incorrect; rerun read-only verification".into(),
        );
    }
    let record = result.record(authorization, proof)?;
    journal.ensure_unchanged(scope)?;
    journal.append(scope, record)?;
    result.confirmed = true;
    result.mode = "confirmed";
    Ok(result)
}

fn bind(target: &Target, adapter: &dyn WriteAdapter) -> Result<Recovery, String> {
    if target.adapter != "eagle" || target.library_id != adapter.library_id() {
        return Err("confirmation requires the explicitly bound Eagle library identity".into());
    }
    Recovery::bind(target)
}

struct OpenJournal {
    file: File,
    identity: Identity,
    snapshot: replay::Snapshot,
}

impl OpenJournal {
    fn load(scope: &Scope<'_>, writable: bool) -> Result<Self, String> {
        let (mut file, identity) = open_file(scope.path, writable)?;
        let snapshot = parse(&mut file, scope)?;
        Ok(Self {
            file,
            identity,
            snapshot,
        })
    }

    fn observe(
        &mut self,
        scope: &Scope<'_>,
        adapter: &mut dyn WriteAdapter,
    ) -> Result<Confirmation, String> {
        let pending = self.snapshot.pending(scope.index)?;
        let journal_sha256 = self.snapshot.sha256.clone();
        let proof = if proof::check_pending_binding(scope, &pending)? {
            Some(verify_current(scope, &pending, adapter, &journal_sha256)?)
        } else {
            None
        };
        Ok(Confirmation {
            mode: "preview",
            confirmed: false,
            confirmable: proof.is_some(),
            journal: scope.path.into(),
            journal_sha256,
            operation: scope.index,
            reason: proof.is_none().then_some(UNBOUND_V1),
            proof,
            historical_status: ItemStatus::Unknown,
            receipt_recorded: false,
            observed_at_stop: pending.stopped.cloned(),
            not_executed_operations: pending.remaining.collect(),
        })
    }

    fn ensure_unchanged(&mut self, scope: &Scope<'_>) -> Result<(), String> {
        let (mut file, identity) = open_file(scope.path, false)?;
        let latest = parse(&mut file, scope)?;
        if identity != self.identity || latest.sha256 != self.snapshot.sha256 {
            return Err("journal changed during confirmation; no confirmation appended".into());
        }
        latest.pending(scope.index)?;
        Ok(())
    }

    fn append(mut self, scope: &Scope<'_>, confirmation: ConfirmationRecord) -> Result<(), String> {
        self.file
            .seek(SeekFrom::End(0))
            .map_err(|e| format!("seek journal end: {e}"))?;
        let mut writer = Writer {
            file: self.file,
            path: scope.path.into(),
            poisoned: false,
        };
        writer
            .append(&Event::ConfirmedCurrentState {
                index: scope.index,
                confirmation,
            })
            .map_err(|e| format!("persist confirmation: {e}"))?;
        let observed = Self::load(scope, false)
            .map_err(|e| format!("confirmation appended but could not be read back: {e}"))?;
        if observed.identity != self.identity || !observed.snapshot.confirmed(scope.index) {
            return Err("confirmation appended but not verified in the bound journal".into());
        }
        Ok(())
    }
}

fn verify_current(
    scope: &Scope<'_>,
    pending: &replay::Pending<'_>,
    adapter: &mut dyn WriteAdapter,
    digest: &str,
) -> Result<Verification, String> {
    let observed = adapter.read_back(pending.operation, pending.plan);
    let evidence = require_plan_proof(pending, &scope.recovery.library.id, observed)?;
    Ok(Verification {
        confirmation_value: scope.token(digest, &evidence)?,
        current_evidence: evidence,
    })
}

fn require_plan_proof(
    pending: &replay::Pending<'_>,
    library: &str,
    observation: Observation,
) -> Result<CurrentEvidence, String> {
    if observation.status != ItemStatus::Applied {
        let reason = observation
            .reason
            .as_deref()
            .unwrap_or("no authoritative evidence");
        return Err(format!(
            "current state does not prove the original plan: {reason}"
        ));
    }
    let value = observation
        .evidence
        .ok_or("adapter did not return current-state evidence")?;
    let evidence = serde_json::from_value(value)
        .map_err(|e| format!("adapter evidence is incomplete: {e}"))?;
    checked_evidence(library, pending, &evidence)?;
    Ok(evidence)
}

pub(super) struct Scope<'a> {
    pub(super) recovery: &'a Recovery,
    pub(super) path: &'a Path,
    pub(super) index: usize,
}

impl Scope<'_> {
    fn token(&self, digest: &str, evidence: &CurrentEvidence) -> Result<String, String> {
        let bytes = serde_json::to_vec(&(
            "resource-batch:confirm-current-state:v1",
            &self.recovery.library,
            self.path,
            self.index,
            digest,
            evidence,
        ))
        .map_err(|e| format!("encode confirmation binding: {e}"))?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    }
}

impl Confirmation {
    fn record(
        &self,
        authorization: ConfirmationAuthorization<'_>,
        proof: &Verification,
    ) -> Result<ConfirmationRecord, String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| format!("invalid confirmation clock: {e}"))?;
        Ok(ConfirmationRecord {
            journal_sha256: self.journal_sha256.clone(),
            confirmation_value: proof.confirmation_value.clone(),
            operator: authorization.operator.into(),
            reason: authorization.reason.into(),
            confirmed_at_unix_seconds: now.as_secs(),
            current_evidence: proof.current_evidence.clone(),
        })
    }
}

pub(super) fn validate_record(
    scope: &Scope<'_>,
    prefix: &str,
    pending: &replay::Pending<'_>,
    record: &ConfirmationRecord,
) -> bool {
    prefix == record.journal_sha256
        && valid_audit(&record.operator, &record.reason)
        && record.confirmed_at_unix_seconds > 0
        && matches!(proof::check_pending_binding(scope, pending), Ok(true))
        && checked_evidence(
            &scope.recovery.library.id,
            pending,
            &record.current_evidence,
        )
        .is_ok()
        && scope
            .token(prefix, &record.current_evidence)
            .is_ok_and(|value| value == record.confirmation_value)
}

fn valid_audit(operator: &str, reason: &str) -> bool {
    valid_audit_text(operator, 256) && valid_audit_text(reason, 4096)
}

fn valid_audit_text(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && !text.contains('\0') && text.len() <= max
}
