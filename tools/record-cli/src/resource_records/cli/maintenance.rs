use super::{
    add_adapter,
    args::{Args, RECONCILE_BATCH, Reconcile},
    batch, bind_batch_target, library_path, markdown, open_eagle, resources_dir, storage,
};
use serde_json::{Value, json};

pub(super) fn run(a: &Args) -> Result<Value, String> {
    let action = a.positionals[0].as_str();
    let mut result = match action {
        RECONCILE_BATCH => reconcile(a, a.reconcile.as_ref().ok_or("missing reconcile target")?)?,
        _ => index(a, action)?,
    };
    add_adapter(&mut result, a);
    result["action"] = json!(action);
    Ok(result)
}

fn index(a: &Args, action: &str) -> Result<Value, String> {
    let path = library_path(a)?;
    let dir = resources_dir(a);
    match action {
        "check-index" => markdown::check(&path, dir),
        "rebuild-index" => storage::sync(&path, dir),
        "initialize-index" => open_eagle(a, &path)?.initialize_current_index(a.apply),
        _ => Err("unsupported maintenance action".into()),
    }
}

fn reconcile(a: &Args, selection: &Reconcile) -> Result<Value, String> {
    let target = bind_batch_target(a)?;
    let mut eagle = open_eagle(a, &target.library_path)?;
    let journal = &selection.journal;
    let operation = selection.operation;
    let observation = if let Some(confirmation) = &selection.confirmation {
        let authorization = batch::ConfirmationAuthorization {
            value: &confirmation.value,
            operator: &confirmation.operator,
            reason: &confirmation.reason,
        };
        batch::confirm_current_state(&target, journal, operation, authorization, &mut eagle)?
    } else {
        batch::inspect_confirmation(&target, journal, operation, &mut eagle)?
    };
    serde_json::to_value(observation).map_err(|e| e.to_string())
}
