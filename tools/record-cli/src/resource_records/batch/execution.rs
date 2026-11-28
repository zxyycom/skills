use super::{
    Item, ItemStatus, Observation, Operation, Report, ReportStatus, Request, WriteAdapter, journal,
    registration::{ApprovedSource, StagedSource},
};
use serde_json::Value;
use std::path::Path;

pub(super) fn stage_all(
    approved: Vec<Option<ApprovedSource>>,
    directory: &Path,
) -> Result<Vec<Option<ReadySource>>, String> {
    approved
        .into_iter()
        .enumerate()
        .map(|(i, source)| {
            source
                .map(|approved| prepare_source(approved, directory))
                .transpose()
                .map_err(|e| format!("operation {}: {e}", i + 1))
        })
        .collect()
}

pub(super) struct ReadySource {
    approved: ApprovedSource,
    staged: StagedSource,
}

fn prepare_source(approved: ApprovedSource, directory: &Path) -> Result<ReadySource, String> {
    let staged = approved.stage(directory)?;
    Ok(ReadySource { approved, staged })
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
    journal: &mut journal::Writer,
    report: &mut Report,
) {
    for ((op, source), item) in request
        .operations()
        .iter()
        .zip(sources)
        .zip(&mut report.operations)
    {
        if let Err(reason) = execute_one(op, source.as_ref(), adapter, journal, item) {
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
    journal: &mut journal::Writer,
    item: &mut Item,
) -> Result<(), String> {
    use journal::Event;
    let index = item.index;
    let plan = prepare_operation(adapter, op, source).map_err(|reason| {
        item.observation = Observation::reason(ItemStatus::NotApplied, reason.clone());
        match journal.append(&Event::Failed { index, reason }) {
            Ok(()) => "operation failed before commit; later operations were not executed".into(),
            Err(error) => format!("pre-commit failure could not be persisted: {error}"),
        }
    })?;
    journal
        .append(&Event::Pending {
            index,
            plan: plan.clone(),
            origin: source.map(|s| s.approved.origin()),
        })
        .map_err(|error| {
            item.observation = Observation::reason(
                ItemStatus::NotApplied,
                "pending persistence failed before commit",
            );
            format!("persist pending: {error}")
        })?;
    if let Some(source) = source
        && let Err(reason) = source.approved.recheck()
    {
        let observed = Observation::reason(ItemStatus::NotApplied, reason);
        item.observation = observed.clone();
        return Err(persist_stop(
            journal,
            index,
            "registration source changed before commit".into(),
            observed,
        ));
    }
    commit_and_observe(op, &plan, adapter, journal, item)
}

fn commit_and_observe(
    op: &Operation,
    plan: &Value,
    adapter: &mut dyn WriteAdapter,
    journal: &mut journal::Writer,
    item: &mut Item,
) -> Result<(), String> {
    use journal::Event;
    let index = item.index;
    let receipt = adapter.commit(op, plan).and_then(|()| {
        journal
            .append(&Event::Receipt { index })
            .map_err(|e| format!("persist commit receipt: {e}"))
    });
    let observed = adapter.read_back(op, plan);
    item.observation = observed.clone().checked(receipt.is_ok());
    if item.observation.status != ItemStatus::Applied || receipt.is_err() {
        let reason = match receipt {
            Err(error) => {
                format!("commit receipt unavailable; stopped for reconciliation: {error}")
            }
            Ok(()) => "readback did not prove application; stopped for reconciliation".into(),
        };
        return Err(persist_stop(journal, index, reason, observed));
    }
    persist_verified(journal, index, item)
}

fn persist_verified(
    journal: &mut journal::Writer,
    index: usize,
    item: &Item,
) -> Result<(), String> {
    let observation = item.observation.clone();
    if let Err(error) = journal.append(&journal::Event::Verified {
        index,
        observation: observation.clone(),
    }) {
        return Err(persist_stop(
            journal,
            index,
            format!("persist verified result: {error}"),
            observation,
        ));
    }
    Ok(())
}

fn persist_stop(
    journal: &mut journal::Writer,
    index: usize,
    reason: String,
    observation: Observation,
) -> String {
    let event = journal::Event::Stopped {
        index,
        reason: reason.clone(),
        observation,
    };
    match journal.append(&event) {
        Ok(()) => reason,
        Err(error) => format!("{reason}; failed to persist the stop observation: {error}"),
    }
}
