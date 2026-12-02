use super::*;

type CommandParser = fn(&Args) -> Result<MutationCommand, ArgumentError>;

pub(super) fn parse(command: &str, args: &Args) -> Result<MutationCommand, ArgumentError> {
    let parsers: &[(&str, CommandParser)] = &[
        ("archive", parse_archive),
        ("mark-aligned", parse_mark_aligned),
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

fn parse_archive(args: &Args) -> Result<MutationCommand, ArgumentError> {
    args.positionals(1, usize::MAX)?;
    Ok(MutationCommand::Decision(DecisionCommand::Archive {
        selectors: args.positional.clone(),
        keep_unrecorded_history: args.has("keep-unrecorded-history"),
    }))
}

fn parse_mark_aligned(args: &Args) -> Result<MutationCommand, ArgumentError> {
    let position = |i: usize| args.positional[i].clone();
    args.positionals(1, 1)?;
    Ok(MutationCommand::Decision(DecisionCommand::MarkAligned {
        selector: position(0),
    }))
}

fn parse_publish(args: &Args) -> Result<MutationCommand, ArgumentError> {
    let preflight = args.has("preflight");
    let position = |i: usize| args.positional[i].clone();
    args.positionals(1, 1)?;
    Ok(MutationCommand::Decision(DecisionCommand::Publish {
        selector: position(0),
        alignment: alignment(&args.required("alignment")?)?,
        keep_unrecorded_history: args.has("keep-unrecorded-history"),
        preflight,
    }))
}

fn parse_sync_index(args: &Args) -> Result<MutationCommand, ArgumentError> {
    let preflight = args.has("preflight");
    args.positionals(0, 0)?;
    Ok(MutationCommand::Decision(DecisionCommand::SyncIndex {
        selectors: args.values("select"),
        preflight,
    }))
}

fn parse_stage(args: &Args) -> Result<MutationCommand, ArgumentError> {
    args.positionals(1, usize::MAX)?;
    Ok(MutationCommand::Decision(DecisionCommand::Stage {
        selectors: args.positional.clone(),
        scope: scope(args.one("scope").as_deref().unwrap_or("all"))?,
    }))
}
