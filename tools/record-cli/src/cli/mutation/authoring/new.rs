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
            return Reply::Failed(
                transaction_error(error),
                Some(
                    json!({"status":"error","changed":false,"committed":false,"writtenPaths":[],"unknownPaths":[]}),
                ),
            );
        }
    };
    let mut result = crate::transaction::run_transaction(&context.root, &mut operation);
    let mut warnings = Vec::new();
    let (verified, mut body) = transaction_body(&mut result, |prepared| {
        warnings = prepared.warnings.clone();
        project_new(prepared, is_decision, preview)
    });
    if verified {
        return Reply::Done(body, warnings);
    }
    if result.committed
        && let Some(prepared) = result.planned_value.take()
    {
        // A completed commit point proves creation, not the prepared readiness.
        add_creation_identity(&mut body, prepared.id, prepared.source_path, is_decision);
    }
    Reply::transaction_failure(&result, body)
}

fn project_new(
    prepared: crate::mutations::authoring::PreparedNew,
    is_decision: bool,
    preview: Option<crate::mutations::contract::Alignment>,
) -> serde_json::Value {
    let mut body = serde_json::json!({"readiness":{"scaffoldValid":prepared.scaffold_valid,"bodyReady":prepared.body_ready,"resourceReady":prepared.resource_ready},"warnings":prepared.warnings});
    add_creation_identity(&mut body, prepared.id, prepared.source_path, is_decision);
    if let Some(preview) = preview {
        body["alignmentPreview"] = serde_json::json!(preview);
    }
    body
}

fn add_creation_identity(body: &mut Value, id: String, source_path: String, is_decision: bool) {
    body["created"] = true.into();
    body["id"] = id.clone().into();
    body["sourcePath"] = source_path.into();
    if is_decision {
        body["decisionId"] = id.into();
    }
}
