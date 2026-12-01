use crate::cli::*;

mod arguments;
mod build;
mod filters;
use arguments::{ParsedArguments, parse_arguments, validate_presence};
use build::QueryBuilder;
use filters::{QueryFilters, parse_filters};

const QUERY_COMMANDS: &[&str] = &["check", "show", "trace"];

/// Query command parser; mutations and help have separate entry points.
pub fn parse_query(domain: Domain, argv: &[String]) -> Result<QueryInvocation, ArgumentError> {
    let (mode, ParsedArguments { values, positional }) = query_mode(domain, argv)?;
    let get = |key: &str| values.get(key).and_then(|v| v.first()).cloned();
    let location = parse_location(domain, &values)?;
    let QueryFilters {
        tags,
        relation,
        direction,
        status,
        alignment,
    } = parse_filters(domain, mode, &values)?;
    let command = QueryBuilder {
        domain,
        values: &values,
        positional: &positional,
        tags,
        relation,
        direction,
        status,
        alignment,
    }
    .build(mode)?;
    Ok(QueryInvocation {
        root: location.root,
        directory: location.directory,
        json: values.contains_key("json"),
        config: get("config"),
        key: get("key"),
        explicit_location: location.explicit,
        command,
    })
}

fn query_mode(domain: Domain, argv: &[String]) -> Result<(&str, ParsedArguments), ArgumentError> {
    let command = argv
        .first()
        .ok_or_else(|| ArgumentError("missing command".into()))?;
    if !QUERY_COMMANDS.contains(&command.as_str()) {
        return Err(ArgumentError(format!(
            "unsupported query command: {command}"
        )));
    }
    let mut parsed = parse_arguments(domain, command, argv)?;
    let mode = if command == "show" {
        let mode = show_mode(&mut parsed)?;
        arguments::validate_mode_options(domain, mode, &parsed.values)?;
        mode
    } else {
        command.as_str()
    };
    validate_presence(mode, &parsed.values, &parsed.positional)?;
    Ok((mode, parsed))
}

fn show_mode(parsed: &mut ParsedArguments) -> Result<&'static str, ArgumentError> {
    let candidate = parsed.values.remove("candidate").is_some();
    let query = parsed
        .values
        .remove("query")
        .and_then(|v| v.into_iter().next());
    match (candidate, query, parsed.positional.is_empty()) {
        (false, None, true) => Ok("list"),
        (false, None, false) => Ok("show"),
        (true, None, true) => Ok("candidates"),
        (true, None, false) => Ok("show-candidate"),
        (false, Some(text), true) => {
            parsed.positional.push(text);
            Ok("search")
        }
        _ => Err(ArgumentError(
            "--candidate, --query and a selector are mutually exclusive".into(),
        )),
    }
}

struct Location {
    root: String,
    directory: String,
    explicit: bool,
}

fn parse_location(
    domain: Domain,
    values: &HashMap<String, Vec<String>>,
) -> Result<Location, ArgumentError> {
    let explicit_location =
        values.contains_key("root") || values.contains_key(domain.directory_option());
    if explicit_location && values.contains_key("key") {
        return Err(ArgumentError(
            "--root/--investigations-dir conflict with --key".into(),
        ));
    }
    let get = |key: &str| values.get(key).and_then(|v| v.first()).cloned();
    let root = get("root").unwrap_or_else(|| ".".into());
    let directory =
        get(domain.directory_option()).unwrap_or_else(|| domain.default_directory().into());
    Ok(Location {
        root,
        directory,
        explicit: explicit_location,
    })
}
