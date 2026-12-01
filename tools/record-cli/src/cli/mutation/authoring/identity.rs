use super::*;
use crate::cli::{
    decision_identity::decision_identity_reply,
    investigation_identity::investigation_identity_reply,
};

pub(in crate::cli::mutation) fn decision(
    context: &MutationContext<'_>,
    intent: DecisionCommand,
) -> Reply {
    use crate::mutations::identity::decision::{Action, DecisionIdentityOperation};
    let (selector, action, preflight) = match intent {
        DecisionCommand::Rename {
            source,
            target,
            rename_recorded,
            preflight,
        } => (
            source,
            Action::Rename {
                target,
                confirm_recorded: preflight || rename_recorded,
            },
            preflight,
        ),
        DecisionCommand::Discard {
            selector,
            delete_recorded,
        } => (
            selector,
            Action::Discard {
                confirm_recorded: delete_recorded,
            },
            false,
        ),
        _ => unreachable!(),
    };
    let op = DecisionIdentityOperation {
        collection: context.collection.clone(),
        index_path: context.index_path.clone(),
        selector,
        action,
    };
    decision_identity_reply(context.command, &context.root, op, preflight)
}

pub(in crate::cli::mutation) fn investigation(
    context: &MutationContext<'_>,
    intent: InvestigationCommand,
) -> Reply {
    use crate::mutations::identity::investigation::{Action, InvestigationIdentityOperation};
    let (selector, action, preflight) = match intent {
        InvestigationCommand::Rename {
            source,
            target,
            rename_recorded_report,
            rename_recorded_candidate,
            preflight,
        } => (
            source,
            Action::Rename {
                target,
                confirm_recorded_report: preflight || rename_recorded_report,
                confirm_recorded_candidate: preflight || rename_recorded_candidate,
            },
            preflight,
        ),
        InvestigationCommand::Discard {
            selector,
            delete_recorded,
            delete_owned_resources,
        } => (
            selector,
            Action::Discard {
                confirm_recorded: delete_recorded,
                delete_owned_resources,
            },
            false,
        ),
        _ => unreachable!(),
    };
    let op = InvestigationIdentityOperation {
        collection: context.collection.clone(),
        index_path: context.index_path.clone(),
        selector,
        action,
    };
    investigation_identity_reply(context.command, &context.root, op, preflight)
}
