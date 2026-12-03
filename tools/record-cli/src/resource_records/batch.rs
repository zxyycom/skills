//! Static request validation and non-transactional batch execution.
mod execution;
mod planned;
mod registration;
mod request;
#[cfg(test)]
mod tests;

pub(super) use request::{Metadata, Operation, Request, Source};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(super) struct Target {
    pub library_id: String,
    pub library_path: PathBuf,
}

#[derive(Debug)]
pub(super) enum PrepareError {
    Rejected(String),
    Unknown(String),
}

impl From<String> for PrepareError {
    fn from(reason: String) -> Self {
        Self::Rejected(reason)
    }
}

impl From<&str> for PrepareError {
    fn from(reason: &str) -> Self {
        Self::Rejected(reason.into())
    }
}

impl std::fmt::Display for PrepareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rejected(reason) | Self::Unknown(reason) => f.write_str(reason),
        }
    }
}

#[derive(Debug)]
pub(super) enum CommitError {
    NotApplied(String),
    Unknown(String),
}

impl From<String> for CommitError {
    fn from(reason: String) -> Self {
        Self::Unknown(reason)
    }
}

impl From<&str> for CommitError {
    fn from(reason: &str) -> Self {
        Self::Unknown(reason.into())
    }
}

impl std::fmt::Display for CommitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotApplied(reason) | Self::Unknown(reason) => f.write_str(reason),
        }
    }
}

/// Plans are in-memory inputs to commit and authoritative readback.
pub(super) trait WriteAdapter {
    type Plan;
    fn library_id(&self) -> &str;
    /// Bound, read-only planning. Never substitute write preflight: it may
    /// acquire a writer lock or probe a companion mailbox.
    fn preview(
        &mut self,
        _operation: &Operation,
        _source: Option<&Source>,
    ) -> Result<Self::Plan, PrepareError> {
        Err("adapter does not support read-only batch plans".into())
    }
    fn preview_fields<'a>(&self, _plan: &'a Self::Plan) -> Result<(&'a str, bool, Value), String> {
        Err("adapter does not support read-only batch plans".into())
    }
    /// Reject known-unsupported actions, fields and combinations without writing.
    fn capability(&self, operation: &Operation) -> Result<(), String>;
    /// Read current authoritative state and check operation preconditions.
    fn prepare(
        &mut self,
        operation: &Operation,
        source: Option<&Source>,
    ) -> Result<Self::Plan, PrepareError>;
    /// The sole library mutation boundary. Ok means a trustworthy commit receipt.
    fn commit(&mut self, operation: &Operation, plan: &Self::Plan) -> Result<(), CommitError>;
    /// Observe authoritative state without mutation; old-looking state alone is
    /// not proof of non-application if an unobserved side effect was possible.
    /// Applied is an independent proof of the exact *current* plan state, not
    /// historical proof of a successful commit call or receipt.
    fn read_back(&mut self, operation: &Operation, plan: &Self::Plan) -> Observation;
    /// An adapter may use a proven rejection in addition to current readback.
    fn observe_commit(
        &mut self,
        operation: &Operation,
        plan: &Self::Plan,
        _commit: &Result<(), CommitError>,
    ) -> Observation {
        self.read_back(operation, plan)
    }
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

    fn checked(mut self) -> Self {
        match self.status {
            ItemStatus::Applied if self.evidence.as_ref().is_none_or(Value::is_null) => {
                self.status = ItemStatus::Unknown;
                self.reason = Some("adapter did not provide applied readback evidence".into());
            }
            ItemStatus::Conflict => self.status = ItemStatus::Unknown,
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

#[cfg(test)]
pub(super) fn apply<A: WriteAdapter>(
    request: &Request,
    request_file: &Path,
    target: &Target,
    adapter: &mut A,
) -> Result<Report, String> {
    apply_checked(request, request_file, target, adapter, None)
}

pub(super) use planned::preview;

pub(super) fn local_sources(
    request: &Request,
    file: &Path,
    library: &Path,
    stage: Option<&Path>,
) -> Result<LocalSources, String> {
    let approved = request.sources(file, Some(library))?;
    match stage {
        Some(dir) => Ok(LocalSources::Staged(execution::stage_at(approved, dir)?)),
        None => Ok(LocalSources::Preview(
            approved
                .into_iter()
                .map(|source| source.map(|s| s.description().clone()))
                .collect(),
        )),
    }
}

pub(super) enum LocalSources {
    Staged(Vec<Option<execution::ReadySource>>),
    Preview(Vec<Option<Source>>),
}

impl LocalSources {
    pub(super) fn get(&self, i: usize) -> Option<&Source> {
        match self {
            Self::Staged(sources) => sources[i].as_ref().map(execution::ReadySource::source),
            Self::Preview(sources) => sources[i].as_ref(),
        }
    }
}

impl Report {
    pub(super) fn local(request: &Request) -> Self {
        Self::new(request)
    }

    pub(super) fn record(
        &mut self,
        position: usize,
        status: ItemStatus,
        reason: Option<String>,
        evidence: Option<Value>,
    ) {
        self.operations[position].observation = Observation {
            status,
            reason,
            evidence,
        };
    }

    pub(super) fn stop(&mut self, reason: String) {
        self.reason = Some(reason);
    }
    pub(super) fn local_applied(&mut self) {
        self.status = ReportStatus::Applied;
    }
}

pub(super) fn apply_checked<A: WriteAdapter>(
    request: &Request,
    request_file: &Path,
    target: &Target,
    adapter: &mut A,
    expected: Option<&str>,
) -> Result<Report, String> {
    request.check_apply_mode(expected)?;
    check_identity(request, target, adapter)?;
    let mut report = Report::new(request);
    if supports_all(request, adapter, &mut report) {
        let approved = request.sources(request_file, Some(&target.library_path))?;
        let sources = execution::stage_all(approved)?;
        execution::run(request, &sources, adapter, &mut report, expected);
    }
    Ok(report)
}

fn check_identity<A: WriteAdapter>(
    request: &Request,
    target: &Target,
    adapter: &A,
) -> Result<(), String> {
    if target.library_id != request.library_id() || adapter.library_id() != target.library_id {
        return Err("binding library identity mismatch".into());
    }
    Ok(())
}

fn supports_all<A: WriteAdapter>(request: &Request, adapter: &A, report: &mut Report) -> bool {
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
