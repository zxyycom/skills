//! Static request validation and journaled, non-transactional batch execution.
mod execution;
mod journal;
mod registration;
mod request;
#[cfg(test)]
mod tests;

pub(super) use journal::confirmation::{
    ConfirmationAuthorization, confirm_current_state, inspect_confirmation,
};
pub(super) use request::{Metadata, Operation, Request, Source};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// `recovery_dir` must come from the caller's stable binding for this physical
/// library. Substituting a different directory would hide outstanding writes.
pub(super) struct Target {
    pub library_id: String,
    pub library_path: PathBuf,
    pub recovery_dir: PathBuf,
    pub adapter: String,
}

/// Plans must be sufficient for read-only observation in a new process. Do not
/// journal original media, credentials, or in-memory runtime handles.
pub(super) trait WriteAdapter {
    fn library_id(&self) -> &str;
    /// Reject known-unsupported actions, fields and combinations without writing.
    fn capability(&self, operation: &Operation) -> Result<(), String>;
    /// Read current authoritative state and check operation preconditions.
    fn prepare(&mut self, operation: &Operation, source: Option<&Source>) -> Result<Value, String>;
    /// The sole library mutation boundary. Ok means a trustworthy commit receipt.
    fn commit(&mut self, operation: &Operation, plan: &Value) -> Result<(), String>;
    /// Observe authoritative state without mutation; old-looking state alone is
    /// not proof of non-application if an unobserved side effect was possible.
    /// Applied is an independent proof of the exact *current* plan state, not
    /// historical proof of a successful commit call or receipt.
    fn read_back(&mut self, operation: &Operation, plan: &Value) -> Observation;
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum ItemStatus {
    Applied,
    NotApplied,
    Conflict,
    Unknown,
    NotExecuted,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Observation {
    pub status: ItemStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Value>,
}

impl Observation {
    fn reason(status: ItemStatus, reason: impl Into<String>) -> Self {
        Self {
            status,
            reason: Some(reason.into()),
            evidence: None,
        }
    }

    fn checked(mut self, receipt: bool) -> Self {
        match self.status {
            ItemStatus::Applied if !receipt => {
                self.status = ItemStatus::Unknown;
                self.reason = Some("target observed without a durable commit receipt".into());
            }
            ItemStatus::Applied if self.evidence.as_ref().is_none_or(Value::is_null) => {
                self.status = ItemStatus::Unknown;
                self.reason = Some("adapter did not provide applied readback evidence".into());
            }
            ItemStatus::NotExecuted => {
                return Self::reason(ItemStatus::Unknown, "invalid readback status");
            }
            _ => {}
        }
        self
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report {
    status: ReportStatus,
    library_id: String,
    operations: Vec<Item>,
    #[serde(skip_serializing_if = "Option::is_none")]
    journal: Option<PathBuf>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    reconciliation: Vec<journal::Reconciliation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

impl Report {
    pub fn is_applied(&self) -> bool {
        self.status == ReportStatus::Applied
    }

    fn new(request: &Request) -> Self {
        Self {
            status: ReportStatus::Stopped,
            library_id: request.library_id().into(),
            operations: untouched(request),
            journal: None,
            reconciliation: Vec::new(),
            reason: None,
        }
    }
}

#[derive(PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum ReportStatus {
    Applied,
    Stopped,
}

#[derive(Debug, Serialize)]
struct Item {
    index: usize,
    action: &'static str,
    #[serde(flatten)]
    observation: Observation,
}

fn untouched(request: &Request) -> Vec<Item> {
    request
        .operations()
        .iter()
        .enumerate()
        .map(|(i, op)| Item {
            index: i + 1,
            action: op.action(),
            observation: Observation {
                status: ItemStatus::NotExecuted,
                reason: None,
                evidence: None,
            },
        })
        .collect()
}

pub(super) fn apply(
    request: &Request,
    request_file: &Path,
    target: &Target,
    adapter: &mut dyn WriteAdapter,
) -> Result<Report, String> {
    check_identity(request, target, adapter)?;
    let recovery = journal::Recovery::bind(target)?;
    let mut report = Report::new(request);
    if recovery.inspect(request, adapter, &mut report)? {
        return Ok(report);
    }

    let Some(lock) = recovery.lock()? else {
        recovery.inspect(request, adapter, &mut report)?;
        report.reason =
            Some("writer lock exists or was acquired concurrently; no write attempted".into());
        return Ok(report);
    };
    // The first inspection is useful before reopening request media. Repeat
    // under the writer lock to close the check-to-acquire race.
    let result = apply_locked(request, request_file, &recovery, adapter, &mut report);
    report.finish_lock(lock.release());
    result.map(|()| report)
}

fn check_identity(
    request: &Request,
    target: &Target,
    adapter: &dyn WriteAdapter,
) -> Result<(), String> {
    if target.library_id != request.library_id() || adapter.library_id() != target.library_id {
        return Err("binding library identity mismatch".into());
    }
    Ok(())
}

impl Report {
    fn finish_lock(&mut self, released: std::io::Result<()>) {
        let Err(error) = released else {
            return;
        };
        self.status = ReportStatus::Stopped;
        self.reason = Some(match self.reason.take() {
            Some(reason) => format!("{reason}; writer lock cleanup failed: {error}"),
            None => format!("writer lock cleanup failed: {error}"),
        });
    }
}

fn apply_locked(
    request: &Request,
    request_file: &Path,
    recovery: &journal::Recovery,
    adapter: &mut dyn WriteAdapter,
    report: &mut Report,
) -> Result<(), String> {
    if recovery.inspect_locked(request, adapter, report)? || !supports_all(request, adapter, report)
    {
        return Ok(());
    }
    let approved = request.sources(request_file, Some(recovery.library_path()))?;
    // No staging or commit until every request digest has matched. Prepare all
    // copies before the first write, keeping media out of the recovery journal.
    let sources = execution::stage_all(approved, recovery.directory())?;
    let mut journal = recovery.start(request)?;
    report.journal = Some(journal.path.clone());
    execution::run(request, &sources, adapter, &mut journal, report);
    Ok(())
}

fn supports_all(request: &Request, adapter: &dyn WriteAdapter, report: &mut Report) -> bool {
    let mut supported = true;
    for (i, op) in request.operations().iter().enumerate() {
        if let Err(reason) = adapter.capability(op) {
            report.operations[i].observation = Observation::reason(ItemStatus::NotApplied, reason);
            supported = false;
        }
    }
    if !supported {
        report.reason = Some(
            "adapter capability preflight rejected the batch; no library write attempted".into(),
        );
    }
    supported
}
