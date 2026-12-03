use super::Path;

#[test]
fn fixed_index_plugin_manifests_provide_panel_search_fields() {
    #[derive(serde::Deserialize)]
    struct SearchFields {
        name: String,
        keywords: Vec<String>,
    }

    for plugin in ["eagle-fixed-index-service", "eagle-fixed-index-trial"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(plugin)
            .join("manifest.json");
        let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let fields: SearchFields =
            serde_json::from_reader(file).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            !fields.name.trim().is_empty()
                || fields.keywords.iter().any(|word| !word.trim().is_empty()),
            "{plugin}: empty panel search text"
        );
    }
}

#[test]
fn original_plugin_enforces_read_only_session_and_stream_contract() {
    let skipped = if cfg!(windows) { 0 } else { 2 };
    plugin_suite("eagle-original-service.test.cjs", skipped);
}

#[test]
fn replacement_plugin_enforces_authorization_and_sdk_outcomes() {
    plugin_suite("eagle-write-service.test.cjs", 0);
}

fn plugin_suite(file: &str, skipped: usize) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(file);
    let result = std::process::Command::new("node")
        .args(["--test", "--test-reporter=tap"])
        .arg(fixture)
        .output()
        .expect("Node is required for the isolated Eagle plugin fixtures");
    let stdout = String::from_utf8_lossy(&result.stdout);
    // Do not treat an empty suite, unexpected skip or TODO as evidence.
    assert!(
        result.status.success()
            && stdout.lines().any(|line| {
                line.strip_prefix("# pass ")
                    .and_then(|count| count.parse::<usize>().ok())
                    .is_some_and(|count| count > 0)
            })
            && stdout.lines().any(|line| line == "# todo 0")
            && stdout
                .lines()
                .any(|line| line == format!("# skipped {skipped}")),
        "{stdout}\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}
