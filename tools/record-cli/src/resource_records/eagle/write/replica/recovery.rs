//! Install only a verified same-target snapshot over a still-safe local baseline.
use super::super::local_index::EditLock;
use super::{
    Eagle, IndexStage, Journal, LocalIndex, LocalSnapshot, LocalStage, Observed, Report,
    confirmation::{Reconciliation, reconcile},
    state,
};

pub(super) fn restore_from(
    local: &LocalIndex,
    eagle: &Eagle,
    mut journal: Journal,
) -> Result<Report, String> {
    let mut report = Report::new(local, journal.item());
    let before = {
        let _edit = local.edit()?;
        local.read()?.map(|snapshot| snapshot.projection.revision)
    };
    let (observed, candidate_path) = match reconcile(local, eagle, &journal)? {
        Reconciliation::None => (Observed::read(local, eagle, journal.item(), None)?, None),
        Reconciliation::Confirmed(observed) => {
            let path = journal.candidate(&observed.mark.target_sha256);
            (*observed, Some(path))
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
    };
    journal.check_restore(&observed)?;
    report.index = IndexStage::Read {
        target_sha256: observed.mark.target_sha256.clone(),
    };
    report.body_violations = LocalIndex::body_violations(&observed.snapshot.manifest);

    save_restored(
        local,
        &mut journal,
        before.as_deref(),
        observed,
        &mut report,
    )?;
    if let (None, Some(path)) = (&report.state_error, candidate_path) {
        report.state_error = state::remove_candidate(&path).err();
    }
    Ok(report)
}

fn save_restored(
    local: &LocalIndex,
    journal: &mut Journal,
    before: Option<&str>,
    observed: Observed,
    report: &mut Report,
) -> Result<(), String> {
    let edit = local.edit()?;
    edit.check_high_water(&observed.snapshot.manifest)?;
    // Read without applying the high-water gate to the *old* bytes; an independently
    // observed newer fixed version must not mask the concurrent edit guard.
    let after = local.read()?;
    check_local_baseline(&edit, before, after.as_ref())?;
    let mut mark = observed.mark;
    let retained = retained_revision(journal, after.as_ref(), &observed.snapshot)?;
    // For an identical manifest keep the digest of the actual local bytes.
    mark.local_revision = retained
        .unwrap_or(local_revision(&observed.snapshot))
        .into();
    // The remote bytes are already confirmed. Commit that fact before installing
    // them; retain only the verified old local revision to resume an interrupted
    // install without treating intervening edits as a baseline.
    let high_water = mark.high_water;
    let previous = after
        .as_ref()
        .filter(|_| retained.is_none())
        .map(local_revision);
    journal.begin_restore(mark, previous)?;
    edit.record_seen_high_water(high_water)?;
    if let Some(revision) = retained {
        report.local = LocalStage::Unchanged {
            revision: revision.into(),
        };
    } else {
        let saved = edit.write_bytes(observed.snapshot.bytes)?;
        report.local = LocalStage::Saved {
            revision: saved.projection.revision,
        };
    }
    report.state_error = journal.finish_restore().err();
    Ok(())
}

/// Keep an identical manifest; otherwise allow only initialization or a known unchanged baseline.
fn retained_revision<'a>(
    journal: &Journal,
    current: Option<&'a LocalSnapshot>,
    candidate: &LocalSnapshot,
) -> Result<Option<&'a str>, String> {
    if let Some(current) = current {
        if current.manifest == candidate.manifest {
            return Ok(Some(local_revision(current)));
        }
        let known = journal.confirmed().ok_or(
            "Eagle RESTORE_CONFLICT: existing local main JSON has no confirmed unmodified baseline",
        )?;
        if local_revision(current) != known.local_revision
            && Some(local_revision(current)) != journal.restoring_from()
        {
            return Err(
                "Eagle RESTORE_CONFLICT: local main JSON contains unpublished changes".into(),
            );
        }
    }
    Ok(None)
}

fn local_revision(snapshot: &LocalSnapshot) -> &str {
    &snapshot.projection.revision
}

fn check_local_baseline(
    edit: &EditLock<'_>,
    before: Option<&str>,
    local: Option<&LocalSnapshot>,
) -> Result<(), String> {
    if before != local.map(local_revision) {
        return Err("Eagle RESTORE_CONFLICT: local main JSON changed during replica read".into());
    }
    if edit.has_unsettled_imports(local)? {
        return Err(
            "Eagle RESTORE_CONFLICT: the local main index has unsettled import receipts".into(),
        );
    }
    Ok(())
}
