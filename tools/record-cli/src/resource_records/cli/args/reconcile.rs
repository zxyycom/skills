use super::{Args, parse_number};
use std::path::PathBuf;

pub(in crate::resource_records::cli) const RECONCILE_BATCH: &str = "reconcile-batch";
pub(super) const OPTIONS: &[&str] = &[
    "--journal",
    "--operation",
    "--confirmation-value",
    "--operator",
    "--reason",
    "--apply",
    "--recovery-dir",
];

pub(super) fn takes_value(name: &str) -> bool {
    OPTIONS.contains(&name) && !matches!(name, "--apply" | "--recovery-dir")
}

#[derive(Default)]
pub(super) struct Input {
    journal: Option<PathBuf>,
    operation: Option<usize>,
    value: Option<String>,
    operator: Option<String>,
    reason: Option<String>,
}

pub(in crate::resource_records::cli) struct Reconcile {
    pub journal: PathBuf,
    pub operation: usize,
    pub confirmation: Option<Confirmation>,
}

pub(in crate::resource_records::cli) struct Confirmation {
    pub value: String,
    pub operator: String,
    pub reason: String,
}

impl Input {
    pub(super) fn set(&mut self, name: &str, value: String) -> Result<(), String> {
        match name {
            "--journal" => self.journal = Some(value.into()),
            "--operation" => self.operation = Some(parse_number(name, &value)?),
            "--confirmation-value" => self.value = Some(value),
            "--operator" => self.operator = Some(value),
            "--reason" => self.reason = Some(value),
            _ => unreachable!(),
        }
        Ok(())
    }

    pub(super) fn bind(mut self, args: &mut Args) -> Result<(), String> {
        if args.command != "maintenance"
            || args.positionals.first().map(String::as_str) != Some(RECONCILE_BATCH)
        {
            return Ok(());
        }
        let confirmation = self.confirmation(args.apply)?;
        let journal = self.journal.ok_or("reconcile-batch requires --journal")?;
        if !journal.is_absolute() {
            return Err("--journal must be an absolute path".into());
        }
        args.reconcile = Some(Reconcile {
            journal,
            operation: self
                .operation
                .ok_or("reconcile-batch requires --operation")?,
            confirmation,
        });
        Ok(())
    }

    fn confirmation(&mut self, apply: bool) -> Result<Option<Confirmation>, String> {
        match (
            apply,
            self.value.take(),
            self.operator.take(),
            self.reason.take(),
        ) {
            (false, None, None, None) => Ok(None),
            (true, Some(value), Some(operator), Some(reason)) => Ok(Some(Confirmation {
                value,
                operator,
                reason,
            })),
            (false, ..) => {
                Err("--confirmation-value, --operator and --reason require --apply".into())
            }
            (true, ..) => Err(
                "reconcile-batch --apply requires --confirmation-value, --operator and --reason"
                    .into(),
            ),
        }
    }
}
