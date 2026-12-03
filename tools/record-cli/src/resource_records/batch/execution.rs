use super::{
    Item, ItemStatus, Observation, Operation, PrepareError, Report, ReportStatus, Request,
    WriteAdapter,
    registration::{ApprovedSource, StagedSource},
};

pub(super) fn stage_all(
    approved: Vec<Option<ApprovedSource>>,
) -> Result<Vec<Option<ReadySource>>, String> {
    stage_at(approved, &std::env::temp_dir())
}

pub(super) fn stage_at(
    approved: Vec<Option<ApprovedSource>>,
    directory: &std::path::Path,
) -> Result<Vec<Option<ReadySource>>, String> {
    approved
        .into_iter()
        .enumerate()
        .map(|(i, source)| {
            source
                .map(|source| prepare_source(source, directory))
                .transpose()
                .map_err(|e| format!("operation {}: {e}", i + 1))
        })
        .collect()
}

pub(in crate::resource_records) struct ReadySource {
    approved: ApprovedSource,
    staged: StagedSource,
}

impl ReadySource {
    pub(in crate::resource_records) fn source(&self) -> &super::Source {
        &self.staged.source
    }

    pub(super) fn sha256(&self) -> &str {
        &self.staged.source.sha256
    }
}

fn prepare_source(
    approved: ApprovedSource,
    directory: &std::path::Path,
) -> Result<ReadySource, String> {
    let staged = approved.stage(directory)?;
    Ok(ReadySource { approved, staged })
}

fn prepare_operation<A: WriteAdapter>(
    adapter: &mut A,
    op: &Operation,
    source: Option<&ReadySource>,
) -> Result<A::Plan, PrepareError> {
    if let Some(source) = source {
        source.approved.recheck()?;
    }
    let plan = adapter.prepare(op, source.map(|s| &s.staged.source))?;
    if let Some(source) = source {
        source.approved.recheck()?;
    }
    Ok(plan)
}

pub(super) fn run<A: WriteAdapter>(
    request: &Request,
    sources: &[Option<ReadySource>],
    adapter: &mut A,
    report: &mut Report,
    expected: Option<&str>,
) {
    let hashes: Vec<_> = sources
        .iter()
        .map(|s| s.as_ref().map(ReadySource::sha256))
        .collect();
    let operations = match request.execution_operations(&hashes) {
        Ok(operations) => operations,
        Err(reason) => {
            report.reason = Some(reason);
            return;
        }
    };
    for ((op, source), item) in operations.iter().zip(sources).zip(&mut report.operations) {
        if let Err(reason) = execute_one(op, source.as_ref(), adapter, item, expected) {
            report.reason = Some(reason);
            return;
        }
    }
    report.status = ReportStatus::Applied;
}

fn execute_one<A: WriteAdapter>(
    op: &Operation,
    source: Option<&ReadySource>,
    adapter: &mut A,
    item: &mut Item,
    expected: Option<&str>,
) -> Result<(), String> {
    let plan = prepare_operation(adapter, op, source)
        .and_then(|plan| {
            if let Some(expected) = expected {
                super::planned::check_plan(adapter, &plan, expected)
                    .map_err(PrepareError::Rejected)?;
            }
            Ok(plan)
        })
        .map_err(|reason| {
            // This attempt did not call commit, but a previous attempt with
            // this durable request ID may already have issued Add.
            match reason {
                PrepareError::Unknown(reason) => {
                    item.observation = Observation::reason(ItemStatus::Unknown, reason);
                    "prior import was not confirmed; reconcile before retry".to_owned()
                }
                PrepareError::Rejected(reason) => {
                    item.observation = Observation::reason(ItemStatus::NotApplied, reason);
                    "operation failed before commit; later operations were not executed".to_owned()
                }
            }
        })?;
    let receipt = adapter.commit(op, &plan);
    item.observation = adapter.observe_commit(op, &plan, &receipt).checked();
    match item.observation.status {
        ItemStatus::Applied => Ok(()),
        ItemStatus::NotApplied => {
            Err("operation did not take effect; later operations were not executed".into())
        }
        _ => Err(match receipt {
            Err(error) => format!(
                "commit was not confirmed: {error}; check current library state before retry"
            ),
            Ok(()) => {
                "readback did not prove application; check current library state before retry"
                    .into()
            }
        }),
    }
}
