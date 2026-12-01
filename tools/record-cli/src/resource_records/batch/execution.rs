use super::{
    Item, ItemStatus, Observation, Operation, Report, ReportStatus, Request, WriteAdapter,
    registration::{ApprovedSource, StagedSource},
};
use serde_json::Value;

pub(super) fn stage_all(
    approved: Vec<Option<ApprovedSource>>,
) -> Result<Vec<Option<ReadySource>>, String> {
    approved
        .into_iter()
        .enumerate()
        .map(|(i, source)| {
            source
                .map(prepare_source)
                .transpose()
                .map_err(|e| format!("operation {}: {e}", i + 1))
        })
        .collect()
}

pub(super) struct ReadySource {
    approved: ApprovedSource,
    staged: StagedSource,
    _directory: tempfile::TempDir,
}

impl ReadySource {
    pub(super) fn sha256(&self) -> &str {
        &self.staged.source.sha256
    }
}

fn prepare_source(approved: ApprovedSource) -> Result<ReadySource, String> {
    let directory =
        tempfile::tempdir().map_err(|e| format!("create registration staging directory: {e}"))?;
    let staged = approved.stage(directory.path())?;
    Ok(ReadySource {
        approved,
        staged,
        _directory: directory,
    })
}

fn prepare_operation(
    adapter: &mut dyn WriteAdapter,
    op: &Operation,
    source: Option<&ReadySource>,
) -> Result<Value, String> {
    if let Some(source) = source {
        source.approved.recheck()?;
    }
    let plan = adapter.prepare(op, source.map(|s| &s.staged.source))?;
    if let Some(source) = source {
        source.approved.recheck()?;
    }
    Ok(plan)
}

pub(super) fn run(
    request: &Request,
    sources: &[Option<ReadySource>],
    adapter: &mut dyn WriteAdapter,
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

fn execute_one(
    op: &Operation,
    source: Option<&ReadySource>,
    adapter: &mut dyn WriteAdapter,
    item: &mut Item,
    expected: Option<&str>,
) -> Result<(), String> {
    let plan = prepare_operation(adapter, op, source)
        .and_then(|plan| {
            if let Some(expected) = expected {
                super::planned::check_plan(&plan, expected)?;
            }
            Ok(plan)
        })
        .map_err(|reason| {
            // This attempt did not call commit, but a previous attempt with
            // this durable request ID may already have issued Add.
            if reason.starts_with("Eagle IMPORT_UNCONFIRMED:") {
                item.observation = Observation::reason(ItemStatus::Unknown, reason);
                return "prior import was not confirmed; reconcile before retry".to_owned();
            }
            item.observation = Observation::reason(ItemStatus::NotApplied, reason);
            "operation failed before commit; later operations were not executed".to_owned()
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
