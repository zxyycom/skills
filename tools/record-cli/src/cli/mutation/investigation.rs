use super::*;

mod services;

pub(super) fn run(
    context: MutationContext<'_>,
    operation: InvestigationCommand,
    policy: crate::resource_review::policy::Policy,
) -> i32 {
    match operation {
        InvestigationCommand::Stage { selectors, scope } => {
            services::stage(context, selectors, scope)
        }
        InvestigationCommand::SyncIndex {
            selectors,
            preflight,
        } => services::sync_index(context, selectors, preflight),
        other => author(&context, other, &policy).emit(context.command, context.json),
    }
}
pub(super) fn author(
    context: &MutationContext<'_>,
    operation: InvestigationCommand,
    policy: &crate::resource_review::policy::Policy,
) -> Reply {
    match operation {
        InvestigationCommand::New {
            selector,
            title,
            question,
            tags,
            relations,
            formed_at,
        } => {
            let input = crate::mutations::authoring::NewInput::Investigation {
                title,
                question,
                tags,
                relations,
                formed_at,
            };
            authoring::new(context, selector, input, None)
        }
        InvestigationCommand::Publish {
            selectors,
            preflight,
        } => services::publish(context, selectors, preflight, policy),
        InvestigationCommand::SetRelations { groups, preflight } => {
            authoring::investigation_relations(context, groups, preflight)
        }
        intent @ (InvestigationCommand::Rename { .. } | InvestigationCommand::Discard { .. }) => {
            authoring::investigation_identity(context, intent)
        }
        _ => Reply::error(
            context.command,
            crate::transaction::TxError::new("not-implemented", "unsupported authoring operation"),
        ),
    }
}
