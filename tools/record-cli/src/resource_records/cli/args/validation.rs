use super::{Args, is_command};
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
    "--index-path",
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
            validate_read(a)?;
            validate_trace(a)
        }
        "fetch" => validate_read(a),
        "batch" => validate_batch(a),
        "maintenance" => validate_maintenance(a),
        "sync" | "restore" => validate_replica(a, seen),
        _ => Err("unknown or missing command".into()),
    }
}

fn validate_replica(a: &Args, seen: &HashSet<String>) -> Result<(), String> {
    if !a.eagle || !a.positionals.is_empty() {
        return Err("sync and restore are Eagle-only and accept no positional arguments".into());
    }
    if ["--confirm", "--display", "--expected-target-sha256"]
        .into_iter()
        .filter(|option| seen.contains(*option))
        .count()
        > 1
    {
        return Err(
            "--confirm, --display, and --expected-target-sha256 are mutually exclusive".into(),
        );
    }
    if a.expected_target_sha256
        .as_deref()
        .is_some_and(|s| !crate::resource_records::byte_copy::valid_sha256(s))
    {
        return Err("--expected-target-sha256 requires 64 lowercase hexadecimal characters".into());
    }
    Ok(())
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
            "--include-members",
            "--direction",
            "--depth",
            "--max-nodes",
            "--max-edges",
        ],
        "fetch" => &["--cache-dir"],
        "batch" => &["--request-file", "--apply", "--preview", "--expect-plan"],
        "sync" => &["--expected-target-sha256", "--confirm", "--display"],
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
    if a.index_path.is_some() {
        return Err("--index-path is Eagle-only".into());
    }
    Ok(())
}

fn validate_eagle_target(a: &Args) -> Result<(), String> {
    let static_preview = a.command == "batch" && !a.apply && !a.preview;
    let bound = a.library.is_some() && a.library_id.is_some();
    if a.root.is_some() || a.dir.is_some() || !(static_preview || bound) {
        return Err(
            "Eagle requires --library and --library-id, not --root or --resources-dir".into(),
        );
    }
    validate_index_binding(a, bound)
}

fn validate_index_binding(a: &Args, bound: bool) -> Result<(), String> {
    match (&a.index_path, &a.index_cache) {
        (Some(path), _) if !bound || !std::path::Path::new(path).is_absolute() => {
            return Err("--index-path requires an absolute path and explicit Eagle binding".into());
        }
        (Some(_), Some(_)) => {
            return Err("--index-path and legacy --index-cache-dir are mutually exclusive".into());
        }
        _ => (),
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
    let bound = a.library_id.is_some() && explicit_target(a);
    match (a.preview, a.apply, bound) {
        (true, true, _) => return Err("--preview and --apply are mutually exclusive".into()),
        (true, false, false) => {
            return Err("batch --preview requires explicit target and --library-id".into());
        }
        (false, true, false) => {
            return Err("batch --apply requires explicit target and --library-id".into());
        }
        _ => {}
    }
    if a.expect_plan
        .as_deref()
        .is_some_and(|digest| !a.apply || !crate::resource_records::byte_copy::valid_sha256(digest))
    {
        return Err(
            "--expect-plan requires --apply and 64 lowercase hexadecimal characters".into(),
        );
    }
    Ok(())
}

fn validate_maintenance(a: &Args) -> Result<(), String> {
    if let [action, reference] = a.positionals.as_slice() {
        return validate_maintenance_target(a, action, reference);
    }
    let [action] = a.positionals.as_slice() else {
        return Err("expected exactly one maintenance action; see --help".into());
    };
    match (action.as_str(), a.eagle, a.apply) {
        ("check-index", false, false) | ("initialize-index", true, false) => Ok(()),
        ("rebuild-index", false, true) if explicit_target(a) => Ok(()),
        _ => Err("maintenance action or target is not supported; see --help".into()),
    }
}

fn validate_maintenance_target(a: &Args, action: &str, reference: &str) -> Result<(), String> {
    match (action, a.eagle, a.apply) {
        ("migrate-index", true, false)
            if crate::resource_records::byte_copy::valid_sha256(reference) =>
        {
            Ok(())
        }
        ("migrate-index", true, false) => {
            Err("migrate-index requires the expected whole-file SHA-256".into())
        }
        ("sync-name", true, false) => ExactRef::parse(reference).map(|_| ()),
        _ => Err("unsupported maintenance action or target".into()),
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
    if a.eagle && a.view.is_some() {
        return Err("--brief and --tree are Markdown-only".into());
    }
    if a.body && a.query.is_none() {
        return Err("--body requires --query".into());
    }
    Ok(())
}

fn validate_trace(a: &Args) -> Result<(), String> {
    if a.include_members
        && !ExactRef::parse(&a.positionals[0]).is_ok_and(|reference| reference.member.is_none())
    {
        return Err("--include-members requires a whole-version anchor (RESOURCE@VERSION)".into());
    }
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
