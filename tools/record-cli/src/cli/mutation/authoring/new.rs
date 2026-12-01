use super::*;

pub(in crate::cli::mutation) fn new(
    context: &MutationContext<'_>,
    selector: String,
    input: crate::mutations::authoring::NewInput,
    preview: Option<crate::mutations::contract::Alignment>,
) -> Reply {
    use crate::mutations::authoring::{NewInput, NewOperation};
    let is_decision = matches!(input, NewInput::Decision { .. });
    let mut operation = match NewOperation::new(context.collection.clone(), selector, input) {
        Ok(value) => value,
        Err(error) => {
            return Reply::error_with_facts(
                context.command,
                error,
                Some(
                    json!({"status":"error","changed":false,"committed":false,"writtenPaths":[],"unknownPaths":[]}),
                ),
            );
        }
    };
    let id = operation.id.clone();
    let result = crate::transaction::run_transaction(&context.root, &mut operation);
    finish_new(
        context,
        result,
        NewFacts {
            id,
            is_decision,
            preview,
        },
    )
}

struct NewFacts {
    id: String,
    is_decision: bool,
    preview: Option<crate::mutations::contract::Alignment>,
}

fn finish_new(
    context: &MutationContext<'_>,
    mut result: crate::transaction::TransactionOutcome<crate::mutations::authoring::PreparedNew>,
    facts: NewFacts,
) -> Reply {
    let NewFacts {
        id,
        is_decision,
        preview,
    } = facts;
    let committed = result.committed;
    let mut warnings = Vec::new();
    let (verified, mut body) = transaction_body(&mut result, |prepared| {
        warnings = prepared.warnings.clone();
        project_new(prepared, is_decision, preview)
    });
    if !verified && committed {
        add_committed_creation(&mut body, id, is_decision);
    }
    if verified {
        return Reply::Done(body, warnings);
    }
    Reply::Failed(transaction_failure_envelope(context.command, &result, body))
}

fn project_new(
    prepared: crate::mutations::authoring::PreparedNew,
    is_decision: bool,
    preview: Option<crate::mutations::contract::Alignment>,
) -> serde_json::Value {
    let mut body = serde_json::json!({"created":true,"id":prepared.id,"sourcePath":prepared.source_path,"readiness":{"scaffoldValid":prepared.scaffold_valid,"bodyReady":prepared.body_ready,"resourceReady":prepared.resource_ready},"warnings":prepared.warnings});
    if is_decision {
        body["decisionId"] = body["id"].clone();
    }
    if let Some(preview) = preview {
        body["alignmentPreview"] = serde_json::json!(preview);
    }
    body
}

fn add_committed_creation(body: &mut serde_json::Value, id: String, is_decision: bool) {
    body["created"] = true.into();
    body["id"] = id.clone().into();
    body["sourcePath"] = if is_decision {
        format!("{id}.md")
    } else {
        format!("_candidate.{id}")
    }
    .into();
    if is_decision {
        body["decisionId"] = id.into();
    }
}
