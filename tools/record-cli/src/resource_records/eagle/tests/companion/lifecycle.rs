use std::{path::Path, process::Command};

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

pub(super) fn plugin_fixture(name: &str) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/eagle-plugin-lifecycle.test.cjs");
    let result = Command::new("node")
        .args(["--test", "--test-reporter=tap", "--test-name-pattern", name])
        .arg(fixture)
        .output()
        .expect("Node is required for the offline Eagle plugin lifecycle fixtures");
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(
        result.status.success() && stdout.lines().any(|line| line == format!("ok 1 - {name}")),
        "{stdout}\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn companion_plugin_keeps_one_watcher_and_surfaces_watcher_failure() {
    plugin_fixture("companion lifecycle");
}

#[test]
fn trial_plugin_prevents_concurrent_submit_and_reports_missing_receipt_after_sdk() {
    plugin_fixture("trial lifecycle");
}
