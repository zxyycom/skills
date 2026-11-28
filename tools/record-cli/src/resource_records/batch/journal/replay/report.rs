use super::super::{Reconciliation, Recovery, confirmation::open_file};
use super::{Damage, Phase, Snapshot, parse};
use crate::resource_records::batch::{ItemStatus, Operation, Request, WriteAdapter};
use std::{io::BufReader, path::PathBuf};

pub(in crate::resource_records::batch::journal) fn reconcile(
    path: PathBuf,
    recovery: &Recovery,
    request: &Request,
    adapter: &mut dyn WriteAdapter,
) -> Option<Reconciliation> {
    let mut report = Reconciliation {
        journal: path,
        status: ItemStatus::Unknown,
        reason: String::new(),
        operations: Vec::new(),
        observed_at_stop: None,
        origin: None,
        confirmed_replay: false,
    };
    let path = &report.journal;
    match open_file(path, false)
        .and_then(|(file, _)| parse(&mut BufReader::new(file), recovery, path))
    {
        Ok(snapshot) => snapshot
            .reconcile(request, adapter, &mut report)
            .then_some(report),
        Err(reason) => {
            report.reason = reason;
            Some(report)
        }
    }
}

impl Snapshot {
    fn reconcile(
        mut self,
        request: &Request,
        adapter: &mut dyn WriteAdapter,
        report: &mut Reconciliation,
    ) -> bool {
        report.observed_at_stop = self.state.stopped.take();
        report.origin = self.state.origin.take();
        if self.state.damage == Damage::None && matches!(self.state.phase, Phase::Confirmed) {
            report.confirmed_replay =
                overlaps_attempted(request, &self.header.request, self.state.next);
            report.reason =
                "the original attempted prefix is closed without a historical receipt".into();
            return report.confirmed_replay;
        }
        let Some((status, reason, operations)) = self.state.observe(&self.header.request, adapter)
        else {
            return false;
        };
        (report.status, report.reason, report.operations) = (status, reason, operations);
        true
    }
}

fn overlaps_attempted(new: &Request, old: &Request, index: usize) -> bool {
    old.operations()[..=index].iter().any(|attempted| {
        new.operations()
            .iter()
            .any(|op| same_attempt(op, attempted))
    })
}

fn same_attempt(first: &Operation, second: &Operation) -> bool {
    match (first, second) {
        (Operation::Register { reference: a, .. }, Operation::Register { reference: b, .. }) => {
            a == b
        }
        _ => first == second,
    }
}
