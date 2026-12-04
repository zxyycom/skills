//! Confirm a fixed snapshot by its whole-file digest before consuming it.
use super::{Eagle, IndexStage, Journal, LocalIndex, Mark, Observed, Report, state};

pub(super) fn confirm_from(
    local: &LocalIndex,
    eagle: &Eagle,
    mut journal: Journal,
    display: bool,
) -> Result<Report, String> {
    let mut report = Report::new(local, journal.item());
    if journal.restoring_from().is_some() {
        return Err("Eagle RESTORE_CONFLICT: interrupted local install; complete explicit restore before confirming".into());
    }
    let observed = match reconcile(local, eagle, &journal)? {
        Reconciliation::Confirmed(observed) => {
            report.index = IndexStage::Confirmed {
                target_sha256: observed.mark.target_sha256.clone(),
            };
            report.state_error = accept_candidate(local, &mut journal, observed.mark).err();
            observed.snapshot
        }
        Reconciliation::Unconfirmed {
            candidate_sha256,
            detail,
        } => {
            report.index = IndexStage::Unknown {
                candidate_sha256,
                detail,
            };
            return Ok(report);
        }
        Reconciliation::None => {
            let known = journal.confirmed().ok_or(
                "Eagle REPLICA_STATE: no pending or previously confirmed snapshot for this fixed target",
            )?;
            let observed =
                Observed::read(local, eagle, journal.item(), Some(&known.target_sha256))?;
            report.index = IndexStage::Confirmed {
                target_sha256: observed.mark.target_sha256,
            };
            observed.snapshot
        }
    };
    if display && report.state_error.is_none() {
        report.update_display(eagle, &observed);
    }
    Ok(report)
}

pub(super) enum Reconciliation {
    None,
    Confirmed(Box<Observed>),
    Unconfirmed {
        candidate_sha256: String,
        detail: String,
    },
}

pub(super) fn reconcile(
    local: &LocalIndex,
    eagle: &Eagle,
    journal: &Journal,
) -> Result<Reconciliation, String> {
    let Some(candidate) = journal.pending()? else {
        return Ok(Reconciliation::None);
    };
    let outcome = match Observed::read(local, eagle, journal.item(), Some(&candidate.target_sha256))
    {
        Ok(mut observed) => {
            observed.mark.local_revision = candidate.local_revision;
            Reconciliation::Confirmed(Box::new(observed))
        }
        Err(detail) => Reconciliation::Unconfirmed {
            candidate_sha256: candidate.target_sha256,
            detail,
        },
    };
    Ok(outcome)
}

fn accept_candidate(local: &LocalIndex, journal: &mut Journal, mark: Mark) -> Result<(), String> {
    let path = journal.candidate(&mark.target_sha256);
    local.edit()?.record_seen_high_water(mark.high_water)?;
    journal.confirm(mark)?;
    state::remove_candidate(&path)
}
