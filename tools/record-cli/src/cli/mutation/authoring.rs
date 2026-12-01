//! Single-command and batch authoring share the same operations and receipts.
use super::*;
use crate::mutations::contract::{
    DecisionRelationKind, InvestigationRelationKind, RelationGroup, SourceReview,
};
use crate::transaction::{TransactionOperation, TxError};
use serde_json::{Value, json};

pub(in crate::cli) enum Reply {
    Done(Value, Vec<String>),
    Failed(Value),
}

impl Reply {
    pub(in crate::cli) fn error(command: &str, error: TxError) -> Self {
        Self::error_with_facts(command, error, None)
    }

    fn error_with_facts(command: &str, error: TxError, facts: Option<Value>) -> Self {
        let error = transaction_error(error);
        let mut failure = json!({"version":2,"command":command,"ok":false,"error":error,"diagnostics":error.diagnostics});
        if let Some(facts) = facts {
            failure["result"] = facts;
        }
        Self::Failed(failure)
    }

    pub(super) fn emit(self, command: &str, json: bool) -> i32 {
        match self {
            Self::Done(body, warnings) => emit_success(command, json, false, &body, &warnings),
            Self::Failed(envelope) => {
                if json {
                    println!("{envelope}");
                } else {
                    eprintln!("{envelope}");
                }
                1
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
            Err(error) => Reply::error(context.command, error),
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
        Reply::Failed(transaction_failure_envelope(context.command, &result, body))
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
