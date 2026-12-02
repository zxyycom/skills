use crate::cli::*;

mod arguments;
mod build;
mod filters;
use arguments::{ParsedArguments, parse_arguments, validate_mode_options};
use build::QueryBuilder;
use filters::{QueryFilters, parse_filters};

enum Mode {
    Check,
    List,
    Detail(String),
    CandidateList,
    CandidateDetail(String),
    Search(String),
    Trace(String),
}

impl Mode {
    fn label(&self) -> &'static str {
        match self {
            Self::Check => "check",
            Self::List => "show list mode",
            Self::Detail(_) => "show detail mode",
            Self::CandidateList | Self::CandidateDetail(_) => "show --candidate",
            Self::Search(_) => "show --query",
            Self::Trace(_) => "trace",
        }
    }
}

/// Query command parser; mutations and help have separate entry points.
pub fn parse_query(domain: Domain, argv: &[String]) -> Result<QueryInvocation, ArgumentError> {
    let command = argv
        .first()
        .ok_or_else(|| ArgumentError("missing command".into()))?;
    if !matches!(command.as_str(), "check" | "show" | "trace") {
        return Err(ArgumentError(format!(
            "unsupported query command: {command}"
        )));
    }
    let ParsedArguments {
        mut values,
        positional,
    } = parse_arguments(argv)?;
    let mode = query_mode(command, &mut values, positional)?;
    validate_mode_options(domain, &mode, &values)?;
    let get = |key: &str| values.get(key).and_then(|v| v.first()).cloned();
    let location = parse_location(domain, &values)?;
    let QueryFilters {
        tags,
        relation,
        direction,
        status,
        alignment,
    } = parse_filters(domain, &mode, &values)?;
    let command = QueryBuilder {
        domain,
        values: &values,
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

fn query_mode(
    command: &str,
    values: &mut HashMap<String, Vec<String>>,
    mut positional: Vec<String>,
) -> Result<Mode, ArgumentError> {
    if positional.iter().any(String::is_empty) {
        return Err(ArgumentError("empty positional argument".into()));
    }
    let count = positional.len();
    match (command, count) {
        ("check", 0) => Ok(Mode::Check),
        ("trace", 1) => Ok(Mode::Trace(positional.remove(0))),
        ("show", 0 | 1) => show_mode(values, positional.pop()),
        ("show", _) => Err(ArgumentError("show accepts at most one selector".into())),
        ("check", _) => Err(ArgumentError(
            "check expects 0 positional argument(s)".into(),
        )),
        ("trace", _) => Err(ArgumentError(
            "trace expects 1 positional argument(s)".into(),
        )),
        _ => unreachable!("command was checked before argument parsing"),
    }
}

fn show_mode(
    values: &mut HashMap<String, Vec<String>>,
    selector: Option<String>,
) -> Result<Mode, ArgumentError> {
    for option in ["candidate", "query"] {
        if values.get(option).is_some_and(|entries| entries.len() > 1) {
            return Err(ArgumentError(format!("--{option} may occur only once")));
        }
    }
    let candidate = values.remove("candidate").is_some();
    let query = values.remove("query").and_then(|mut v| v.pop());
    match (candidate, query, selector) {
        (false, None, None) => Ok(Mode::List),
        (false, None, Some(selector)) => Ok(Mode::Detail(selector)),
        (true, None, None) => Ok(Mode::CandidateList),
        (true, None, Some(selector)) => Ok(Mode::CandidateDetail(selector)),
        (false, Some(text), None) => Ok(Mode::Search(text)),
        _ => Err(ArgumentError(
            "--query cannot be combined with --candidate or a selector".into(),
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
