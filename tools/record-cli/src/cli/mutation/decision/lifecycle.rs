use super::*;
use crate::{
    mutations::decision::lifecycle::{
        operation::{ArchiveOperation, MarkAlignedOperation, PreparedArchive, ReactivateOperation},
        preparation::PreparedLifecycle,
    },
    protocol::Diagnostic,
    transaction::{TransactionOutcome, run_transaction},
};

pub(super) fn run(context: MutationContext<'_>, intent: DecisionCommand) -> i32 {
    let (command, json) = (context.command, context.json);
    match intent {
        DecisionCommand::Archive {
            selectors,
            keep_unrecorded_history,
        } => output_lifecycle_transaction(
            command,
            json,
            archive(&context, selectors, keep_unrecorded_history),
            |prepared| lifecycle_details(prepared.lifecycle),
        ),
        DecisionCommand::MarkAligned { selector } => output_lifecycle_transaction(
            command,
            json,
            mark_aligned(&context, selector),
            lifecycle_details,
        ),
        _ => unreachable!("only short lifecycle commands are routed here"),
    }
}

pub(super) fn author(context: &MutationContext<'_>, intent: DecisionCommand) -> Reply {
    match intent {
        DecisionCommand::Reactivate {
            selector,
            alignment,
            preflight,
        } => reactivate(context, selector, alignment, preflight),
        DecisionCommand::Archive {
            selectors,
            keep_unrecorded_history,
        } => lifecycle_reply(
            context.command,
            archive(context, selectors, keep_unrecorded_history),
            |prepared| lifecycle_details(prepared.lifecycle),
        ),
        DecisionCommand::MarkAligned { selector } => lifecycle_reply(
            context.command,
            mark_aligned(context, selector),
            lifecycle_details,
        ),
        _ => unreachable!("only lifecycle actions are routed here"),
    }
}

fn reactivate(
    context: &MutationContext<'_>,
    selector: String,
    alignment: crate::mutations::contract::Alignment,
    preflight: bool,
) -> Reply {
    let mut operation = ReactivateOperation {
        collection: context.collection.clone(),
        index_path: context.index_path.clone(),
        selector,
        alignment,
    };
    authoring::transaction(context, &mut operation, preflight, |prepared, phase| {
        let mut body = lifecycle_details(prepared);
        if phase == ReviewPhase::Preflight {
            body["preflight"] = true.into();
        }
        (body, vec![])
    })
}

fn archive(
    context: &MutationContext<'_>,
    selectors: Vec<String>,
    keep_unrecorded_history: bool,
) -> TransactionOutcome<PreparedArchive> {
    let mut operation = ArchiveOperation {
        collection: context.collection.clone(),
        index_path: context.index_path.clone(),
        selectors,
        keep_unrecorded_history,
    };
    run_transaction(&context.root, &mut operation)
}

fn mark_aligned(
    context: &MutationContext<'_>,
    selector: String,
) -> TransactionOutcome<PreparedLifecycle> {
    let mut operation = MarkAlignedOperation {
        collection: context.collection.clone(),
        index_path: context.index_path.clone(),
        selector,
    };
    run_transaction(&context.root, &mut operation)
}

fn lifecycle_scope(errors: &[Diagnostic]) -> Option<&'static str> {
    errors
        .iter()
        .any(|diagnostic| diagnostic.target.is_some())
        .then_some("Decision Markdown files and derived decision index")
}

fn lifecycle_reply<T>(
    command: &str,
    mut result: TransactionOutcome<T>,
    project: impl FnOnce(T) -> serde_json::Value,
) -> Reply {
    let (verified, mut body) = transaction_body(&mut result, project);
    if verified {
        return Reply::Done(body, vec![]);
    }
    if let Some(scope) = lifecycle_scope(&result.errors) {
        body["scope"] = scope.into();
    }
    Reply::Failed(transaction_failure_envelope(command, &result, body))
}

fn output_lifecycle_transaction<T>(
    command: &str,
    json: bool,
    mut result: TransactionOutcome<T>,
    success: impl FnOnce(T) -> serde_json::Value,
) -> i32 {
    if let Some(scope) = lifecycle_scope(&result.errors) {
        let (_, mut body) = transaction_body(&mut result, |_| serde_json::Value::Null);
        body["scope"] = scope.into();
        if json {
            println!("{}", transaction_failure_envelope(command, &result, body));
        } else {
            show_selection_diagnostics(&result.errors);
        }
        return 1;
    }
    output_transaction(command, json, result, success)
}
