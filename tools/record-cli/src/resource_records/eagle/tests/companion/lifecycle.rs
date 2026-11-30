use std::{path::Path, process::Command};

fn plugin_fixture(name: &str) {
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
