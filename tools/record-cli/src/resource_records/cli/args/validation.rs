use super::{Args, RECONCILE_BATCH, is_command, reconcile};
use crate::resource_records::projection::{ExactRef, component};
use std::collections::HashSet;

const GLOBAL: &[&str] = &[
    "--json",
    "--adapter",
    "--root",
    "--resources-dir",
    "--library",
    "--library-id",
    "--index-cache-dir",
];
const SHOW_LIST: &[&str] = &[
    "--collection",
    "--descendants",
    "--kind",
    "--tag",
    "--slot",
    "--query",
    "--body",
    "--offset",
    "--limit",
    "--brief",
    "--tree",
];

pub(super) fn validate_args(a: &Args, seen: &HashSet<String>) -> Result<(), String> {
    validate_flags(a, seen)?;
    validate_target(a)?;
    validate_command(a, seen)
}

fn validate_command(a: &Args, seen: &HashSet<String>) -> Result<(), String> {
    match a.command.as_str() {
        "show" => {
            validate_show(a, seen)?;
            validate_read(a)
        }
        "trace" => {
            validate_trace(a)?;
            validate_read(a)
        }
        "fetch" => validate_read(a),
        "batch" => validate_batch(a),
        "maintenance" => validate_maintenance(a),
        _ => Err("unknown or missing command".into()),
    }
}

fn validate_flags(a: &Args, seen: &HashSet<String>) -> Result<(), String> {
    if !is_command(&a.command) {
        return Err("unknown or missing command".into());
    }
    if seen.iter().any(|option| {
        !GLOBAL.contains(&option.as_str()) && !command_options(a).contains(&option.as_str())
    }) {
        return Err("option is not applicable to this command".into());
    }
    Ok(())
}

fn command_options(a: &Args) -> &'static [&'static str] {
    match a.command.as_str() {
        "show" if a.positionals.is_empty() => SHOW_LIST,
        "trace" => &[
            "--type",
            "--direction",
            "--depth",
            "--max-nodes",
            "--max-edges",
        ],
        "fetch" => &["--cache-dir"],
        "batch" => &["--request-file", "--apply", "--recovery-dir"],
        "maintenance"
            if a.positionals
                .first()
                .is_some_and(|action| action == RECONCILE_BATCH) =>
        {
            reconcile::OPTIONS
        }
        "maintenance" => &["--apply"],
        _ => &[],
    }
}

fn validate_target(a: &Args) -> Result<(), String> {
    if a.root.is_some() && a.library.is_some() {
        return Err("--root and --library are mutually exclusive".into());
    }
    if a.library_id.as_deref().is_some_and(|id| !component(id)) {
        return Err("invalid --library-id".into());
    }
    if a.eagle {
        return validate_eagle_target(a);
    }
    if a.index_cache.is_some() {
        return Err("--index-cache-dir is Eagle-only".into());
    }
    Ok(())
}

fn validate_eagle_target(a: &Args) -> Result<(), String> {
    let static_preview = a.command == "batch" && !a.apply;
    let bound = a.library.is_some() && a.library_id.is_some();
    if a.root.is_some() || a.dir.is_some() || !(static_preview || bound) {
        return Err(
            "Eagle requires --library and --library-id, not --root or --resources-dir".into(),
        );
    }
    Ok(())
}

fn validate_read(a: &Args) -> Result<(), String> {
    let target = match a.positionals.as_slice() {
        [] if a.command == "show" => return Ok(()),
        [target] => target,
        _ => return Err(format!("invalid positional arguments for {}", a.command)),
    };
    if a.command == "fetch" {
        let _ = a.cache.as_ref().ok_or("fetch requires --cache-dir")?;
        return ExactRef::parse(target).map(|_| ());
    }
    if target.contains('@') {
        return ExactRef::parse(target).map(|_| ());
    }
    if !component(target) {
        return Err("invalid record ID".into());
    }
    Ok(())
}

fn validate_batch(a: &Args) -> Result<(), String> {
    if !a.positionals.is_empty() || a.request.is_none() {
        return Err("batch requires --request-file and no positional arguments".into());
    }
    if !a.apply && a.recovery.is_some() {
        return Err("--recovery-dir requires --apply".into());
    }
    let bound = a.library_id.is_some() && a.recovery.is_some() && explicit_target(a);
    if a.apply && !bound {
        return Err(
            "batch --apply requires explicit target, --library-id and --recovery-dir".into(),
        );
    }
    Ok(())
}

fn validate_maintenance(a: &Args) -> Result<(), String> {
    let [action] = a.positionals.as_slice() else {
        return Err("expected exactly one maintenance action; see --help".into());
    };
    match (action.as_str(), a.eagle, a.apply) {
        ("check-index", false, false) | ("initialize-index", true, _) => Ok(()),
        ("rebuild-index", false, true) if explicit_target(a) => Ok(()),
        (RECONCILE_BATCH, _, _) => validate_reconcile_binding(a),
        _ => Err("maintenance action or target is not supported; see --help".into()),
    }
}

fn validate_reconcile_binding(a: &Args) -> Result<(), String> {
    if a.eagle && a.recovery.is_some() {
        Ok(())
    } else {
        Err("reconcile-batch requires --adapter eagle and --recovery-dir".into())
    }
}

fn explicit_target(a: &Args) -> bool {
    a.library.is_some() || a.root.is_some()
}

fn validate_show(a: &Args, seen: &HashSet<String>) -> Result<(), String> {
    validate_view(a, seen)?;
    if a.descendants && a.collection.is_none() {
        return Err("--descendants requires --collection".into());
    }
    if a.kind
        .as_deref()
        .is_some_and(|s| !matches!(s, "collection" | "resource"))
    {
        return Err("invalid kind".into());
    }
    Ok(())
}

fn validate_view(a: &Args, seen: &HashSet<String>) -> Result<(), String> {
    if seen.contains("--brief") && seen.contains("--tree") {
        return Err("--brief and --tree are mutually exclusive".into());
    }
    if a.eagle && (a.view.is_some() || a.body) {
        return Err("--brief, --tree and --body are Markdown-only".into());
    }
    if a.body && a.query.is_none() {
        return Err("--body requires --query".into());
    }
    Ok(())
}

fn validate_trace(a: &Args) -> Result<(), String> {
    if a.direction
        .as_deref()
        .is_some_and(|s| !matches!(s, "upstream" | "downstream" | "both"))
    {
        return Err("invalid direction".into());
    }
    if a.types.iter().any(|kind| {
        !matches!(
            kind.as_str(),
            "input"
                | "preview-of"
                | "version-parent"
                | "parent"
                | "collection"
                | "member"
                | "selection"
                | "reference"
                | "evidence"
        )
    }) {
        return Err("invalid relation type".into());
    }
    Ok(())
}
