use super::*;

pub(super) fn explained_failure(
    code: &str,
    target: &str,
    reason: String,
    recovery: &str,
) -> TxError {
    let diagnostic = crate::protocol::Diagnostic {
        code: code.into(),
        message: reason.clone(),
        path: None,
        target: Some(target.into()),
        cause_category: None,
        operation: None,
        detail: None,
        reason: Some(reason.clone()),
        recovery: Some(recovery.into()),
    };
    TxError::new(code, reason).with_diagnostics(vec![diagnostic])
}

pub(super) fn discard_failure(
    domain: super::super::discard::Domain,
    id: &str,
    resource_count: usize,
    error: super::super::discard::DiscardError,
) -> TxError {
    use super::super::discard::{DiscardError as E, Domain};
    let (code, reason, recovery) = match error {
        E::ResourceDeletionNotConfirmed => (
            "discard",
            format!("{id} owns {resource_count} resource(s); deletion is not confirmed"),
            "Inspect the owned resources before setting delete_owned_resources: true in the discard action.",
        ),
        E::RecordedDeletionNotConfirmed => (
            if domain == Domain::Investigation {
                "recorded-deletion-confirmation-required"
            } else {
                "discard"
            },
            format!("{id} is recorded in Git history; deletion is not confirmed"),
            "Review the recorded identity and confirm its deletion before setting delete_recorded: true in the discard action.",
        ),
        E::ReferencedBy(source) => (
            "discard",
            format!("{id} is referenced by published record {source}"),
            "Remove or replace the published relation before retrying discard.",
        ),
        E::ResourceOwnerReferencedBy(source) => (
            "discard",
            format!("{id} owns resources referenced by published record {source}"),
            "Remove or replace the published resource links before retrying discard.",
        ),
        other => return fail("discard", format!("{other:?}")),
    };
    explained_failure(code, id, reason, recovery)
}

pub(super) fn rename_failure(
    domain: super::super::discard::Domain,
    id: &str,
    target: &str,
    candidate: bool,
    error: super::super::rename::RenameError,
) -> TxError {
    use super::super::{discard::Domain, rename::RenameError as E};
    let (diagnostic_target, reason, recovery) = match error {
        E::IdentityConflict(conflict) => (
            conflict,
            format!("target identity {target} already exists"),
            "Choose an unused identity before retrying rename.",
        ),
        E::PathConflict => (
            target.into(),
            format!("no target path is available for identity {target}"),
            "Resolve the occupied target paths or choose an unused identity before retrying rename.",
        ),
        E::RecordedConfirmationRequired => {
            let recovery = match (domain, candidate) {
                (Domain::Decision, _) => {
                    "Review and confirm the recorded identity change before setting rename_recorded_decision: true in the rename action."
                }
                (Domain::Investigation, true) => {
                    "Review and confirm the recorded candidate identity change before setting rename_recorded_candidate: true in the rename action."
                }
                (Domain::Investigation, false) => {
                    "Review and confirm the recorded report identity change before setting rename_recorded_report: true in the rename action."
                }
            };
            (
                id.into(),
                format!("{id} is recorded in Git history; rename is not confirmed"),
                recovery,
            )
        }
        E::HistoryUnavailable => (
            id.into(),
            format!("Git history for {id} is unavailable"),
            "Restore access to a trustworthy Git history before retrying rename.",
        ),
    };
    explained_failure("rename", &diagnostic_target, reason, recovery)
}
