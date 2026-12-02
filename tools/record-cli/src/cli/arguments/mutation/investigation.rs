use super::*;

type CommandParser = fn(&Args) -> Result<MutationCommand, ArgumentError>;

pub(super) fn parse(command: &str, args: &Args) -> Result<MutationCommand, ArgumentError> {
    let parsers: &[(&str, CommandParser)] = &[
        ("publish", parse_publish),
        ("sync-index", parse_sync_index),
        ("stage", parse_stage),
    ];
    let parser = parsers
        .iter()
        .find(|(name, _)| *name == command)
        .ok_or_else(|| ArgumentError(format!("unknown mutation command: {command}")))?
        .1;
    parser(args)
}

fn parse_publish(args: &Args) -> Result<MutationCommand, ArgumentError> {
    let preflight = args.has("preflight");
    args.positionals(1, usize::MAX)?;
    Ok(MutationCommand::Investigation(
        InvestigationCommand::Publish {
            selectors: args.positional.clone(),
            preflight,
        },
    ))
}

fn parse_sync_index(args: &Args) -> Result<MutationCommand, ArgumentError> {
    let preflight = args.has("preflight");
    args.positionals(0, 0)?;
    Ok(MutationCommand::Investigation(
        InvestigationCommand::SyncIndex {
            selectors: args.values("select"),
            preflight,
        },
    ))
}

fn parse_stage(args: &Args) -> Result<MutationCommand, ArgumentError> {
    args.positionals(1, usize::MAX)?;
    Ok(MutationCommand::Investigation(
        InvestigationCommand::Stage {
            selectors: args.positional.clone(),
            scope: scope(args.one("scope").as_deref().unwrap_or("all"))?,
        },
    ))
}
