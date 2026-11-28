mod reconcile;
mod validation;
pub(super) use reconcile::{RECONCILE_BATCH, Reconcile};
use std::{collections::HashSet, ffi::OsString, iter::Peekable};
use validation::validate_args;

#[derive(Clone, Copy)]
pub(super) enum ListView {
    Brief,
    Tree,
}

#[derive(Default)]
pub(super) struct Args {
    pub command: String,
    pub root: Option<String>,
    pub dir: Option<String>,
    pub library: Option<String>,
    pub library_id: Option<String>,
    pub eagle: bool,
    pub index_cache: Option<String>,
    pub json: bool,
    pub view: Option<ListView>,
    pub positionals: Vec<String>,
    pub collection: Option<String>,
    pub descendants: bool,
    pub kind: Option<String>,
    pub tags: Vec<String>,
    pub slot: Option<String>,
    pub query: Option<String>,
    pub body: bool,
    pub offset: usize,
    pub limit: Option<usize>,
    pub types: Vec<String>,
    pub direction: Option<String>,
    pub depth: Option<usize>,
    pub nodes: Option<usize>,
    pub edges: Option<usize>,
    pub cache: Option<String>,
    pub recovery: Option<String>,
    pub request: Option<String>,
    pub apply: bool,
    pub reconcile: Option<Reconcile>,
}

pub(super) const HELP: &str = concat!(
    "resource-records <show|trace|fetch|batch> [options]\n",
    "  --json --adapter <markdown|eagle> --library <path> --library-id <id>\n",
    "  Markdown: [--root <path>] [--resources-dir <workspace-relative path>]\n",
    "  Eagle: --library <path> --library-id <id> [--index-cache-dir <local path>]\n",
    "  show [<id|id@version[/member]>] | [--query <text> [--body]]\n",
    "       [--collection <id> [--descendants]] [--kind <collection|resource>] [--tag <tag> ...]\n",
    "       [--slot <slot>] [--offset <n>] [--limit <n>] [--brief|--tree (Markdown)]\n",
    "  trace <id@version[/member]|collection-id> [--direction <upstream|downstream|both>]\n",
    "        [--type <type> ...] [--depth <n>] [--max-nodes <n>] [--max-edges <n>]\n",
    "  fetch <id@version[/member]> --cache-dir <path>\n",
    "  batch --request-file <edit.yaml> [--apply --recovery-dir <path>]\n",
    "  maintenance check-index (Markdown, read-only)\n",
    "  maintenance rebuild-index --apply (Markdown derived index only; authorized maintenance)\n",
    "  maintenance initialize-index [--apply] (Eagle; explicit binding and authorized upgrade)\n",
    "  maintenance reconcile-batch --recovery-dir <path> --journal <absolute path> --operation <N>\n",
    "       [--apply --confirmation-value <value> --operator <name> --reason <text>]\n",
    "       Eagle register only; observe by default, --apply appends confirmation to the local journal only.\n",
    "  Exact refs accept /member or #member. No query edits the library."
);

pub(super) struct ParseError {
    pub message: String,
    pub command: String,
    pub json: bool,
}

#[derive(Default)]
struct Scan {
    args: Args,
    reconcile: reconcile::Input,
    seen: HashSet<String>,
    command: Option<String>,
    positional_only: bool,
}

impl Scan {
    fn consume(
        &mut self,
        raw: OsString,
        remaining: &mut Peekable<impl Iterator<Item = OsString>>,
    ) -> Result<(), String> {
        let token = raw.into_string().map_err(|raw| {
            if self.positional_only || !raw.as_encoded_bytes().starts_with(b"-") {
                self.command.get_or_insert_default();
            }
            "argument must be valid Unicode"
        })?;
        if !self.positional_only {
            if token == "--" {
                self.positional_only = true;
                return Ok(());
            }
            if token.starts_with('-') {
                return self.option(&token, remaining);
            }
        }
        if self.command.is_some() {
            self.args.positionals.push(token);
        } else {
            self.command = Some(token);
        }
        Ok(())
    }

    fn option(
        &mut self,
        name: &str,
        remaining: &mut Peekable<impl Iterator<Item = OsString>>,
    ) -> Result<(), String> {
        if let Some(text) = name.strip_prefix("--query=") {
            if !self.seen.insert("--query".into()) {
                return Err("duplicate option --query".into());
            }
            self.args.query = Some(nonempty_option("--query", text.into())?);
            return Ok(());
        }
        let duplicate = !self.seen.insert(name.to_owned()) && !matches!(name, "--tag" | "--type");
        let result = self.set_option(name, remaining);
        if duplicate {
            Err(format!("duplicate option {name}"))
        } else {
            result
        }
    }

    fn set_option(
        &mut self,
        name: &str,
        remaining: &mut Peekable<impl Iterator<Item = OsString>>,
    ) -> Result<(), String> {
        let a = &mut self.args;
        let flag = match name {
            "--json" => &mut a.json,
            "--descendants" => &mut a.descendants,
            "--body" => &mut a.body,
            "--apply" => &mut a.apply,
            "--brief" => {
                a.view = Some(ListView::Brief);
                return Ok(());
            }
            "--tree" => {
                a.view = Some(ListView::Tree);
                return Ok(());
            }
            _ if reconcile::takes_value(name) => {
                return self.reconcile.set(name, option_value(remaining, name)?);
            }
            _ => return set_value(a, name, remaining),
        };
        *flag = true;
        Ok(())
    }
}

fn set_value(
    a: &mut Args,
    name: &str,
    remaining: &mut Peekable<impl Iterator<Item = OsString>>,
) -> Result<(), String> {
    if let Some(dest) = binding_value(a, name) {
        *dest = Some(option_value(remaining, name)?);
        return Ok(());
    }
    if let Some(dest) = query_value(a, name) {
        *dest = Some(option_value(remaining, name)?);
        return Ok(());
    }
    set_typed_value(a, name, remaining)
}

fn set_typed_value(
    a: &mut Args,
    name: &str,
    remaining: &mut Peekable<impl Iterator<Item = OsString>>,
) -> Result<(), String> {
    match name {
        "--tag" => a.tags.push(option_value(remaining, name)?),
        "--type" => a.types.push(option_value(remaining, name)?),
        "--adapter" => a.eagle = parse_adapter(&option_value(remaining, name)?)?,
        "--offset" | "--limit" | "--depth" | "--max-nodes" | "--max-edges" => {
            return set_numeric(a, name, &option_value(remaining, name)?);
        }
        _ => return Err(format!("unknown option {name}")),
    }
    Ok(())
}

fn binding_value<'a>(a: &'a mut Args, name: &str) -> Option<&'a mut Option<String>> {
    Some(match name {
        "--root" => &mut a.root,
        "--resources-dir" => &mut a.dir,
        "--library" => &mut a.library,
        "--library-id" => &mut a.library_id,
        "--index-cache-dir" => &mut a.index_cache,
        "--cache-dir" => &mut a.cache,
        "--recovery-dir" => &mut a.recovery,
        "--request-file" => &mut a.request,
        _ => return None,
    })
}

fn query_value<'a>(a: &'a mut Args, name: &str) -> Option<&'a mut Option<String>> {
    Some(match name {
        "--collection" => &mut a.collection,
        "--kind" => &mut a.kind,
        "--slot" => &mut a.slot,
        "--query" => &mut a.query,
        "--direction" => &mut a.direction,
        _ => return None,
    })
}

fn parse_adapter(raw: &str) -> Result<bool, String> {
    match raw {
        "eagle" => Ok(true),
        "markdown" => Ok(false),
        _ => Err("--adapter must be markdown or eagle".into()),
    }
}

fn option_value(
    remaining: &mut Peekable<impl Iterator<Item = OsString>>,
    name: &str,
) -> Result<String, String> {
    // Preserve command and output mode when an option's value is missing.
    if remaining
        .peek()
        .is_some_and(|s| s.as_encoded_bytes().starts_with(b"--"))
    {
        return Err(format!("{name} requires a value"));
    }
    let value = remaining
        .next()
        .ok_or_else(|| format!("{name} requires a value"))?
        .into_string()
        .map_err(|_| format!("{name} value must be valid Unicode"))?;
    nonempty_option(name, value)
}

fn nonempty_option(name: &str, value: String) -> Result<String, String> {
    if value.trim().is_empty() {
        return Err(format!("{name} requires a non-empty value"));
    }
    Ok(value)
}

fn parse_number(name: &str, raw: &str) -> Result<usize, String> {
    let n = raw
        .parse::<usize>()
        .map_err(|_| format!("invalid {name}"))?;
    if n == 0 && name != "--offset" {
        return Err(format!("{name} must be positive"));
    }
    Ok(n)
}

fn set_numeric(a: &mut Args, name: &str, raw: &str) -> Result<(), String> {
    let n = parse_number(name, raw)?;
    match name {
        "--offset" => a.offset = n,
        "--limit" => a.limit = Some(n),
        "--depth" => a.depth = Some(n),
        "--max-nodes" => a.nodes = Some(n),
        "--max-edges" => a.edges = Some(n),
        _ => unreachable!(),
    }
    Ok(())
}

pub(super) fn is_command(command: &str) -> bool {
    matches!(
        command,
        "show" | "trace" | "fetch" | "batch" | "maintenance"
    )
}

pub(super) fn parse_args(args: Vec<OsString>) -> Result<Args, ParseError> {
    let mut scan = Scan::default();
    let mut remaining = args.into_iter().peekable();
    let mut first_error = None;
    while let Some(raw) = remaining.next() {
        if let Err(error) = scan.consume(raw, &mut remaining) {
            first_error.get_or_insert(error);
        }
    }
    let mut args = scan.args;
    args.command = scan.command.unwrap_or_default();
    let error = first_error.or_else(|| {
        validate_args(&args, &scan.seen)
            .and_then(|()| scan.reconcile.bind(&mut args))
            .err()
    });
    match error {
        Some(message) => Err(ParseError {
            message,
            command: if is_command(&args.command) {
                args.command
            } else {
                String::new()
            },
            json: args.json,
        }),
        None => Ok(args),
    }
}
