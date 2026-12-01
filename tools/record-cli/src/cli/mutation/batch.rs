use super::*;
use crate::{
    cli::arguments::mutation::{
        MutationCommand, MutationInvocation,
        request::{self, Item},
    },
    protocol::CommandError,
    request_yaml::{self, ReadError},
};
use serde_json::{Value, json};
use std::path::Path;

pub(super) fn dispatch(
    domain: Domain,
    file: &str,
    apply: bool,
    preflight: bool,
    invocation: &MutationInvocation,
) -> i32 {
    let mut items = match request_yaml::read(Path::new(file))
        .and_then(|s| request::decode(domain, &s).map_err(ReadError::Invalid))
    {
        Ok(items) => items,
        Err(error) => return request_error(invocation.json, error),
    };
    if preflight && !prepare_preflight(&mut items) {
        return print_error(
            "batch",
            invocation.json,
            CommandError::new(
                "invalid-request",
                "preflight requires exactly one supported action",
            ),
            2,
        );
    }
    // Source selection is checked in all modes, without loading collection records.
    let (context, policy) = match write_context("batch", invocation) {
        Ok(bound) => bound,
        Err(exit) => return exit,
    };
    if !apply && !preflight {
        return emit_success(
            "batch",
            invocation.json,
            false,
            &json!({"status":"static-passed","operations":rows(&items, None),"unchecked":["target","collection state","authorization"]}),
            &[],
        );
    }
    let status = if preflight { "preflight" } else { "applied" };
    execute(context, policy.as_ref(), items, status)
}

fn request_error(json_output: bool, error: ReadError) -> i32 {
    let (code, message, exit) = match error {
        ReadError::Io(message) => ("request-read-error", message, 1),
        ReadError::Invalid(message) => ("invalid-request", message, 2),
    };
    print_error("batch", json_output, CommandError::new(code, message), exit)
}

fn prepare_preflight(items: &mut [Item]) -> bool {
    let [item] = items else { return false };
    match &mut item.command {
        MutationCommand::Decision(
            DecisionCommand::Publish { preflight, .. }
            | DecisionCommand::SetRelations { preflight, .. }
            | DecisionCommand::Rename { preflight, .. }
            | DecisionCommand::Evolve { preflight, .. }
            | DecisionCommand::Reactivate { preflight, .. },
        )
        | MutationCommand::Investigation(
            InvestigationCommand::Publish { preflight, .. }
            | InvestigationCommand::SetRelations { preflight, .. }
            | InvestigationCommand::Rename { preflight, .. },
        ) => *preflight = true,
        _ => return false,
    }
    true
}

fn rows(items: &[Item], status: Option<&str>) -> Vec<Value> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let mut row = json!({"index":i+1,"action":item.action});
            if let Some(status) = status {
                row["status"] = status.into();
            }
            row
        })
        .collect()
}

fn execute(
    mut context: MutationContext<'_>,
    policy: Option<&crate::resource_review::policy::Policy>,
    items: Vec<Item>,
    status: &str,
) -> i32 {
    let mut rows = rows(&items, Some("not-executed"));
    for (i, Item { action, command }) in items.into_iter().enumerate() {
        context.command = action;
        let reply = match command {
            MutationCommand::Decision(op) => decision::author(&context, op),
            MutationCommand::Investigation(op) => {
                investigation::author(&context, op, policy.expect("investigation write policy"))
            }
            MutationCommand::Batch { .. } => {
                unreachable!("request decoder only accepts authoring actions")
            }
        };
        match reply {
            Reply::Done(result, warnings) => {
                for warning in warnings {
                    eprintln!("{warning}");
                }
                rows[i]["status"] = status.into();
                rows[i]["result"] = result;
            }
            Reply::Failed(failure) => return stopped(context.json, rows, i, failure),
        }
    }
    emit_success(
        "batch",
        context.json,
        false,
        &json!({"status":status,"operations":rows}),
        &[],
    )
}

fn stopped(json_output: bool, mut rows: Vec<Value>, i: usize, failure: Value) -> i32 {
    let row = &mut rows[i];
    row["status"] = "failed".into();
    for key in ["result", "error", "diagnostics"] {
        if let Some(value) = failure.get(key) {
            row[key] = value.clone();
        }
    }
    let error = CommandError::new(
        "batch-stopped",
        format!(
            "operation {} failed: {}",
            i + 1,
            failure["error"]["message"]
                .as_str()
                .unwrap_or("unknown error")
        ),
    )
    .with_partial(&json!({"status":"stopped","operations":rows}))
    .expect("JSON values serialize");
    print_error("batch", json_output, error, 1)
}
