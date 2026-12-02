use super::*;
use crate::{
    cli::arguments::mutation::{
        BatchMode, MutationCommand, MutationInvocation,
        request::{self, Item},
    },
    protocol::{CommandError, Diagnostic},
    request_yaml::{self, ReadError},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::Path;

pub(super) fn dispatch(
    domain: Domain,
    file: &str,
    mode: BatchMode,
    invocation: &MutationInvocation,
) -> i32 {
    let mut items = match request_yaml::read(Path::new(file))
        .and_then(|s| request::decode(domain, &s).map_err(ReadError::Invalid))
    {
        Ok(items) => items,
        Err(error) => return request_error(invocation.json, error),
    };
    if matches!(mode, BatchMode::Preflight) && !prepare_preflight(&mut items) {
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
    match mode {
        BatchMode::Static => emit_success(
            "batch",
            invocation.json,
            false,
            &json!({"status":"static-passed","operations":rows(&items, false),"unchecked":["target","collection state","authorization"]}),
            &[],
        ),
        BatchMode::Preflight => execute(context, policy.as_ref(), items, Execution::Preflight),
        BatchMode::Apply => execute(context, policy.as_ref(), items, Execution::Applied),
    }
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

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Execution {
    Preflight,
    Applied,
}

#[derive(Serialize)]
struct Row {
    index: usize,
    action: &'static str,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    outcome: Option<RowOutcome>,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
enum RowOutcome {
    NotExecuted,
    Preflight {
        result: Value,
    },
    Applied {
        result: Value,
    },
    Failed {
        error: CommandError,
        diagnostics: Vec<Diagnostic>,
        #[serde(skip_serializing_if = "Option::is_none")]
        result: Option<Value>,
    },
}

fn rows(items: &[Item], will_execute: bool) -> Vec<Row> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| Row {
            index: i + 1,
            action: item.action,
            outcome: will_execute.then_some(RowOutcome::NotExecuted),
        })
        .collect()
}

fn execute(
    context: MutationContext<'_>,
    policy: Option<&crate::resource_review::policy::Policy>,
    items: Vec<Item>,
    execution: Execution,
) -> i32 {
    let mut rows = rows(&items, true);
    for (row, Item { command, .. }) in rows.iter_mut().zip(items) {
        let outcome = match run_action(&context, policy, command) {
            Reply::Done(result, warnings) => {
                for warning in warnings {
                    eprintln!("{warning}");
                }
                match execution {
                    Execution::Preflight => RowOutcome::Preflight { result },
                    Execution::Applied => RowOutcome::Applied { result },
                }
            }
            Reply::Failed(mut error, result) => {
                let message = format!("operation {} failed: {}", row.index, error.message);
                let diagnostics = std::mem::take(&mut error.diagnostics);
                row.outcome = Some(RowOutcome::Failed {
                    error,
                    diagnostics,
                    result,
                });
                return stopped(context.json, rows, message);
            }
        };
        row.outcome = Some(outcome);
    }
    emit_success(
        "batch",
        context.json,
        false,
        &json!({"status":execution,"operations":rows}),
        &[],
    )
}

fn run_action(
    context: &MutationContext<'_>,
    policy: Option<&crate::resource_review::policy::Policy>,
    command: MutationCommand,
) -> Reply {
    match command {
        MutationCommand::Decision(op) => decision::author(context, op),
        MutationCommand::Investigation(op) => {
            investigation::author(context, op, policy.expect("investigation write policy"))
        }
        MutationCommand::Batch { .. } => {
            unreachable!("request decoder only accepts authoring actions")
        }
    }
}

fn stopped(json_output: bool, rows: Vec<Row>, message: String) -> i32 {
    let error = CommandError::new("batch-stopped", message)
        .with_partial(&json!({"status":"stopped","operations":rows}))
        .expect("batch rows serialize");
    print_error("batch", json_output, error, 1)
}
