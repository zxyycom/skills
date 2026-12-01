use super::*;

mod lifecycle;
mod services;

pub(super) fn run(context: MutationContext<'_>, operation: DecisionCommand) -> i32 {
    match operation {
        DecisionCommand::Stage { selectors, scope } => services::stage(context, selectors, scope),
        DecisionCommand::SyncIndex {
            selectors,
            preflight,
        } => services::sync_index(context, selectors, preflight),
        intent @ (DecisionCommand::Archive { .. } | DecisionCommand::MarkAligned { .. }) => {
            lifecycle::run(context, intent)
        }
        other => author(&context, other).emit(context.command, context.json),
    }
}
pub(super) fn author(context: &MutationContext<'_>, operation: DecisionCommand) -> Reply {
    match operation {
        DecisionCommand::New {
            selector,
            title,
            purpose,
            background,
            decision,
            tags,
            relations,
            preflight_alignment,
        } => {
            let input = crate::mutations::authoring::NewInput::Decision {
                title,
                purpose,
                background,
                decision,
                tags,
                relations,
                preflight_alignment,
            };
            authoring::new(context, selector, input, preflight_alignment)
        }
        operation @ (DecisionCommand::Publish { .. } | DecisionCommand::Evolve { .. }) => {
            services::evolution(context, operation)
        }
        DecisionCommand::SetRelations { groups, preflight } => {
            authoring::decision_relations(context, groups, preflight)
        }
        intent @ (DecisionCommand::Rename { .. } | DecisionCommand::Discard { .. }) => {
            authoring::decision_identity(context, intent)
        }
        intent @ (DecisionCommand::Reactivate { .. }
        | DecisionCommand::Archive { .. }
        | DecisionCommand::MarkAligned { .. }) => lifecycle::author(context, intent),
        _ => Reply::error(
            context.command,
            crate::transaction::TxError::new("not-implemented", "unsupported authoring operation"),
        ),
    }
}
