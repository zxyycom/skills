use super::*;

pub(super) fn command_names(domain: Domain) -> &'static [&'static str] {
    match domain {
        Domain::Decision => &[
            "archive",
            "batch",
            "check",
            "mark-aligned",
            "publish",
            "show",
            "stage",
            "sync-index",
            "trace",
        ],
        Domain::Investigation => &[
            "batch",
            "check",
            "publish",
            "show",
            "stage",
            "sync-index",
            "trace",
        ],
    }
}

fn help_arguments(domain: Domain, command: &str) -> &'static str {
    const COMMON: &[(&str, &str)] = &[
        ("batch", "--request-file PATH [--preflight | --apply]"),
        (
            "show",
            "[[--candidate] [SELECTOR] | --query TEXT] [mode options]",
        ),
        ("publish", "SELECTOR... [--preflight]"),
        ("archive", "SELECTOR... [--keep-unrecorded-history]"),
        ("mark-aligned", "SELECTOR"),
        ("stage", "SELECTOR... [--scope all|index|domain]"),
        ("sync-index", "[--select SELECTOR]... [--preflight]"),
        (
            "trace",
            "SELECTOR [--direction both|predecessors|successors] [--depth N|all] [--max-records N]",
        ),
    ];
    match (domain, command) {
        (Domain::Investigation, "check") => "[--id ID]...",
        (Domain::Decision, "publish") => {
            "SELECTOR --alignment aligned|unaligned [--keep-unrecorded-history] [--preflight]"
        }
        _ => COMMON
            .iter()
            .find(|(name, _)| *name == command)
            .map_or("", |(_, arguments)| arguments),
    }
}

pub(super) fn print_help(domain: Domain, topic: Option<&str>) {
    let executable = match domain {
        Domain::Decision => "decision-records",
        Domain::Investigation => "investigation-report",
    };
    let directory = match domain {
        Domain::Decision => "--decisions-dir",
        Domain::Investigation => "--investigations-dir",
    };
    if let Some(command) = topic {
        println!(
            "Usage: {executable} {command} {} [--root PATH] [{directory} PATH] [--json]",
            help_arguments(domain, command)
        );
        if domain == Domain::Investigation {
            println!("Source: [--key KEY] conflicts with --root and --investigations-dir.");
            println!(
                "Configuration: [--config PATH], otherwise project .investigation-report.json then .local/.investigation-report.local.json. Resource advisories are non-blocking."
            );
        }
        match command {
            "show" => print_show_help(domain, executable),
            "batch" => print_batch_help(domain),
            _ => {}
        }
    } else {
        println!(
            "Usage: {executable} <command> [options]\n\nCommands: {}\n\nUse '{executable} help <command>' for arguments. Global options: --root PATH, {directory} PATH, --json, --help, --version.",
            command_names(domain).join(", ")
        );
        if domain == Domain::Investigation {
            println!(
                "Configuration option: --config PATH. Project and local settings share one schema."
            );
        }
    }
}

fn print_show_help(domain: Domain, executable: &str) {
    println!(concat!(
        "\nModes:\n",
        "  show [filters]                 Published index list.\n",
        "  show --query TEXT [filters]    Search published records; content reads current text, metadata uses index snapshots.\n",
        "  show SELECTOR                  Published record body by full ID or unique name.\n",
        "  show --candidate               Candidate list and readiness.\n",
        "  show --candidate SELECTOR      Selected candidate and readiness; formal names do not participate.\n\n",
        "List filters: --tag TAG (repeatable), --related-to SELECTOR, --direction both|predecessors|successors, ",
        "--relation-type TYPE, --limit N, --offset N, --detail.\n",
        "For lists and searches, supplying --direction requires --related-to SELECTOR."
    ));
    match domain {
        Domain::Decision => println!(concat!(
            "Decision list filters: --status active|archived|all (defaults to active), ",
            "--alignment aligned|unaligned|all, --created-from TIMESTAMP, --created-to TIMESTAMP, --full-time.\n",
            "Decision searches support --status and --alignment; content search does not accept --limit."
        )),
        Domain::Investigation => println!(concat!(
            "Investigation list and search filters: --formed-from TIMESTAMP, --formed-to TIMESTAMP. ",
            "Key selections return each source independently, including partial failures."
        )),
    }
    println!(concat!(
        "Search options: --in content|metadata, --match all|any|phrase, --tag, --related-to, ",
        "--direction, --relation-type, --limit (where supported). Search has no offset.\n",
        "Inspect searchInfo counts, coverage (scanComplete, resultsComplete, previewsComplete) and warnings ",
        "before concluding no match. Published scope may not reflect all current files; ",
        "content searches read current text without proving index freshness.\n",
        "Details and candidates do not accept filters or pagination."
    ));
    println!(
        "\nExamples:\n  {executable} show --tag evidence --limit 10\n  {executable} show --query cache --in metadata --json\n  {executable} show --candidate example"
    );
}

fn print_batch_help(domain: Domain) {
    let fields = match domain {
        Domain::Decision => "      selector: example\n      alignment: aligned",
        Domain::Investigation => "      selectors: [example]",
    };
    println!(
        "\nMinimal YAML request:\n  operations:\n    - action: publish\n{fields}\n\nDefault checks the target binding and complete request without writing or reading target records; --preflight previews one supported action without writing; --apply executes in order and stops on failure without rollback. Apply and preflight are mutually exclusive. See the domain batch request reference and examples."
    );
}
