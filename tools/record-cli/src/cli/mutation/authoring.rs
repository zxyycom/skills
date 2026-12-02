//! Single-command and batch authoring share the same operations and receipts.
use super::*;
use crate::mutations::contract::{
    DecisionRelationKind, InvestigationRelationKind, RelationGroup, SourceReview,
};
use crate::{
    protocol::CommandError,
    transaction::{TransactionOperation, TransactionOutcome, TxError},
};
use serde_json::{Value, json};

pub(in crate::cli) enum Reply {
    Done(Value, Vec<String>),
    Failed(CommandError, Option<Value>),
}

impl Reply {
    pub(in crate::cli) fn error(error: TxError) -> Self {
        Self::Failed(transaction_error(error), None)
    }

    pub(in crate::cli) fn transaction_failure<T>(
        result: &TransactionOutcome<T>,
        facts: Value,
    ) -> Self {
        Self::Failed(transaction_failure_error(result), Some(facts))
    }

    pub(super) fn emit(self, command: &str, json: bool) -> i32 {
        match self {
            Self::Done(body, warnings) => emit_success(command, json, false, &body, &warnings),
            Self::Failed(error, facts) => {
                if !json {
                    show_selection_diagnostics(&error.diagnostics);
                    if let Some(recovery) = &error.recovery {
                        eprintln!("  recovery: {recovery}");
                    }
                }
                let error = match facts {
                    Some(facts) => error.with_partial(&facts).expect("JSON values serialize"),
                    None => error,
                };
                print_error(command, json, error, 1)
            }
        }
    }
}

pub(super) fn transaction<T>(
    context: &MutationContext<'_>,
    operation: &mut impl TransactionOperation<T>,
    preflight: bool,
    project: impl FnOnce(T, ReviewPhase) -> (Value, Vec<String>),
) -> Reply {
    if preflight {
        return match crate::transaction::preflight(&context.root, operation) {
            Ok(plan) => {
                let (mut body, warnings) = project(plan.value, ReviewPhase::Preflight);
                body["changed"] = false.into();
                Reply::Done(body, warnings)
            }
            Err(error) => Reply::error(error),
        };
    }
    let mut result = crate::transaction::run_transaction(&context.root, operation);
    let mut warnings = Vec::new();
    let (ok, body) = transaction_body(&mut result, |prepared| {
        let (body, observed) = project(prepared, ReviewPhase::Prepared);
        warnings = observed;
        body
    });
    if ok {
        Reply::Done(body, warnings)
    } else {
        Reply::transaction_failure(&result, body)
    }
}

fn relations_body<T: serde::Serialize>(
    context: &MutationContext<'_>,
    sources: Vec<SourceReview<T>>,
    phase: ReviewPhase,
    investigation: bool,
) -> (Value, Vec<String>) {
    let preflight = phase == ReviewPhase::Preflight;
    let ids: Vec<_> = sources.iter().map(|s| &s.source_id).collect();
    let mut body = json!({"preflight":preflight,"indexPath":context.index_display,"sourceIds":ids});
    body["relationReview"] = json!(crate::mutations::relations::review(sources, phase));
    if investigation && preflight {
        body["errors"] = json!([]);
    }
    (body, vec![])
}

pub(super) fn decision_relations(
    context: &MutationContext<'_>,
    groups: Vec<RelationGroup<DecisionRelationKind>>,
    preflight: bool,
) -> Reply {
    let mut op = crate::mutations::decision_relations::DecisionRelationsOperation {
        collection: context.collection.clone(),
        index_path: context.index_path.clone(),
        groups,
    };
    transaction(context, &mut op, preflight, |prepared, phase| {
        relations_body(context, prepared.review, phase, false)
    })
}

pub(super) fn investigation_relations(
    context: &MutationContext<'_>,
    groups: Vec<RelationGroup<InvestigationRelationKind>>,
    preflight: bool,
) -> Reply {
    let mut op = crate::mutations::investigation_operation::SetRelationsOperation {
        collection: context.collection.clone(),
        index_path: context.index_path.clone(),
        groups,
    };
    transaction(context, &mut op, preflight, |prepared, phase| {
        relations_body(context, prepared.review, phase, true)
    })
}

mod identity;
pub(super) use identity::{decision as decision_identity, investigation as investigation_identity};
mod new;
pub(super) use new::new;
