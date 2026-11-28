mod report;
pub(super) use report::reconcile;

use super::{
    Event, Header, Observation, Origin, Recovery, StoppedObservation, VERSION,
    confirmation::{self, ConfirmationRecord},
};
use crate::resource_records::batch::{
    Item, ItemStatus, Operation, Request, WriteAdapter, untouched,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{io::BufRead, path::Path};

pub(super) fn parse(
    reader: &mut impl BufRead,
    recovery: &Recovery,
    path: &Path,
) -> Result<Snapshot, String> {
    let (header, mut digest) = read_header(reader, recovery)?;
    let mut state = State {
        items: untouched(&header.request),
        phase: Phase::Ready,
        next: 0,
        damage: Damage::None,
        stopped: None,
        origin: None,
    };
    let validation = Validation {
        recovery,
        path,
        request: &header.request,
        has_recovery_binding: header.recovery_dir.is_some(),
    };
    state.damage = read_events(reader, &mut state, &mut digest, &validation);
    Ok(Snapshot {
        header,
        state,
        sha256: format!("{:x}", digest.finalize()),
    })
}

fn read_header(reader: &mut impl BufRead, recovery: &Recovery) -> Result<(Header, Sha256), String> {
    let mut line = Vec::new();
    reader
        .read_until(b'\n', &mut line)
        .map_err(|e| format!("read journal header: {e}"))?;
    if !line.ends_with(b"\n") {
        return Err("missing or torn journal header".into());
    }
    let header: Header = serde_json::from_slice(&line).map_err(|_| "invalid journal header")?;
    if header.version != VERSION
        || header.library != recovery.library
        || header.request.library_id() != recovery.library.id
    {
        return Err("journal binding or version mismatch".into());
    }
    validate_recovery_dir(&header, recovery)?;
    header
        .request
        .validate()
        .map_err(|_| "invalid journal request")?;
    Ok((header, Sha256::new_with_prefix(line)))
}

fn validate_recovery_dir(header: &Header, recovery: &Recovery) -> Result<(), String> {
    if header
        .recovery_dir
        .as_ref()
        .is_some_and(|path| path != &recovery.dir)
    {
        return Err("journal recovery directory binding mismatch".into());
    }
    Ok(())
}

fn read_events(
    reader: &mut impl BufRead,
    state: &mut State,
    digest: &mut Sha256,
    validation: &Validation<'_>,
) -> Damage {
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return Damage::None,
            Ok(_) if !line.ends_with(b"\n") => return Damage::Torn,
            Ok(_) => {
                if let Ok(event) = serde_json::from_slice(&line)
                    && state.accept(event, validation, digest)
                {
                    digest.update(&line);
                    continue;
                }
            }
            Err(_) => {}
        }
        return Damage::Invalid;
    }
}

struct Validation<'a> {
    recovery: &'a Recovery,
    path: &'a Path,
    request: &'a Request,
    has_recovery_binding: bool,
}

pub(super) struct Snapshot {
    header: Header,
    state: State,
    pub(super) sha256: String,
}

pub(super) struct Pending<'a> {
    pub(super) operation: &'a Operation,
    pub(super) plan: &'a Value,
    pub(super) origin: Option<&'a Origin>,
    pub(super) stopped: Option<&'a StoppedObservation>,
    pub(super) remaining: std::ops::RangeInclusive<usize>,
    pub(super) has_recovery_binding: bool,
}

impl Snapshot {
    pub(super) fn pending(&self, index: usize) -> Result<Pending<'_>, String> {
        self.state.pending(
            &self.header.request,
            index,
            self.header.recovery_dir.is_some(),
        )
    }

    pub(super) fn confirmed(&self, index: usize) -> bool {
        self.state.damage == Damage::None
            && matches!(self.state.phase, Phase::Confirmed)
            && self.state.at(index)
    }
}

enum Phase {
    Ready,
    Pending { plan: Value, receipt: bool },
    Failed,
    Confirmed,
}

#[derive(PartialEq, Eq)]
enum Damage {
    None,
    Torn,
    Invalid,
}

struct State {
    items: Vec<Item>,
    phase: Phase,
    next: usize,
    damage: Damage,
    stopped: Option<StoppedObservation>,
    origin: Option<Origin>,
}

impl State {
    fn accept(&mut self, event: Event, validation: &Validation<'_>, digest: &Sha256) -> bool {
        if let Event::ConfirmedCurrentState {
            index,
            confirmation,
        } = event
        {
            return self.confirm(index, &confirmation, validation, digest);
        }
        self.accept_operation(event)
    }

    fn accept_operation(&mut self, event: Event) -> bool {
        if self.stopped.is_some() || !self.at(event.index()) {
            return false;
        }
        match event {
            Event::Pending { plan, origin, .. } if matches!(self.phase, Phase::Ready) => {
                self.phase = Phase::Pending {
                    plan,
                    receipt: false,
                };
                self.origin = origin;
            }
            Event::Receipt { .. } => return self.mark_receipt(),
            Event::Verified { observation, .. } => return self.verify(observation),
            Event::Failed { reason, .. } if matches!(self.phase, Phase::Ready) => {
                self.items[self.next].observation =
                    Observation::reason(ItemStatus::NotApplied, reason);
                self.phase = Phase::Failed;
            }
            Event::Stopped {
                index,
                reason,
                observation,
            } => {
                return self.stop(StoppedObservation {
                    index,
                    reason,
                    observation,
                });
            }
            _ => return false,
        }
        true
    }

    fn pending<'a>(
        &'a self,
        request: &'a Request,
        index: usize,
        has_recovery_binding: bool,
    ) -> Result<Pending<'a>, String> {
        if self.damage != Damage::None {
            return Err("confirmation requires a complete and valid journal".into());
        }
        let Phase::Pending {
            plan,
            receipt: false,
        } = &self.phase
        else {
            return Err(
                "confirmation requires one unresolved pending operation without a receipt".into(),
            );
        };
        if !self.at(index)
            || self
                .stopped
                .as_ref()
                .is_some_and(|stop| stop.observation.status == ItemStatus::NotApplied)
        {
            return Err("the specified operation is not the unresolved attempt".into());
        }
        Ok(Pending {
            operation: &request.operations()[self.next],
            plan,
            origin: self.origin.as_ref(),
            stopped: self.stopped.as_ref(),
            remaining: index + 1..=request.operations().len(),
            has_recovery_binding,
        })
    }

    fn confirm(
        &mut self,
        index: usize,
        record: &ConfirmationRecord,
        context: &Validation<'_>,
        digest: &Sha256,
    ) -> bool {
        let Ok(pending) = self.pending(context.request, index, context.has_recovery_binding) else {
            return false;
        };
        let prefix = format!("{:x}", digest.clone().finalize());
        let scope = confirmation::Scope {
            recovery: context.recovery,
            path: context.path,
            index,
        };
        if !confirmation::validate_record(&scope, &prefix, &pending, record) {
            return false;
        }
        self.phase = Phase::Confirmed;
        true
    }

    fn stop(&mut self, observation: StoppedObservation) -> bool {
        if matches!(self.phase, Phase::Pending { .. }) {
            self.stopped = Some(observation);
            return true;
        }
        false
    }

    fn mark_receipt(&mut self) -> bool {
        let Phase::Pending { receipt, .. } = &mut self.phase else {
            return false;
        };
        !std::mem::replace(receipt, true)
    }

    fn verify(&mut self, observation: Observation) -> bool {
        let obs = observation.checked(true);
        if obs.status != ItemStatus::Applied
            || !matches!(self.phase, Phase::Pending { receipt: true, .. })
        {
            return false;
        }
        self.items[self.next].observation = obs;
        self.next += 1;
        self.phase = Phase::Ready;
        self.origin = None;
        true
    }

    fn at(&self, index: usize) -> bool {
        self.next < self.items.len() && index == self.next + 1
    }

    fn observe(
        mut self,
        request: &Request,
        adapter: &mut dyn WriteAdapter,
    ) -> Option<(ItemStatus, String, Vec<Item>)> {
        if self.damage == Damage::None
            && (self.next == self.items.len() || matches!(self.phase, Phase::Failed))
        {
            return None;
        }
        if self.damage == Damage::Invalid {
            for item in &mut self.items[self.next..] {
                item.observation = Observation::reason(
                    ItemStatus::Unknown,
                    "journal invalid before possible later records",
                );
            }
            return Some((
                ItemStatus::Unknown,
                "journal event stream is invalid".into(),
                self.items,
            ));
        }
        if let Phase::Pending { plan, receipt } = self.phase {
            let op = &request.operations()[self.next];
            let observation = adapter.read_back(op, &plan).checked(receipt);
            let status = observation.status;
            self.items[self.next].observation = observation;
            return Some((
                status,
                "pending operation was checked by readback only".into(),
                self.items,
            ));
        }
        let reason = if self.damage == Damage::Torn {
            if let Some(item) = self.items.get_mut(self.next) {
                item.observation = Observation::reason(ItemStatus::Unknown, "torn journal record");
            }
            "torn journal record"
        } else {
            "interrupted between operations"
        };
        Some((ItemStatus::Unknown, reason.into(), self.items))
    }
}
