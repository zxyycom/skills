//! Real process exit behavior for location-independent help.
use std::process::Command;

#[cfg(unix)]
#[path = "cli_entry/failure_facts.rs"]
mod failure_facts;

#[cfg(unix)]
#[test]
fn non_unicode_inline_root_preserves_structured_usage_error() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    let output = Command::new(env!("CARGO_BIN_EXE_investigation-report"))
        .arg(OsString::from_vec(b"--root=\xff".to_vec()))
        .args(["show", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let response: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(response["version"], 2);
    assert_eq!(response["command"], "show");
    assert_eq!(response["ok"], false);
    assert_eq!(response["error"]["code"], "invalid-arguments");
    assert!(response["diagnostics"].is_array());
    assert!(
        response["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Unicode")
    );
    assert!(!String::from_utf8_lossy(&output.stderr).contains("panicked"));
}

#[test]
fn decision_show_unknown_option_returns_single_json_object_and_usage_exit() {
    let output = Command::new(env!("CARGO_BIN_EXE_decision-records"))
        .args(["show", "--json", "--definitely-unknown"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["error"]["code"], "invalid-arguments");
}

#[test]
fn investigation_help_show_runs_without_workspace() {
    let workspace = tempfile::tempdir().unwrap();
    let help = Command::new(env!("CARGO_BIN_EXE_investigation-report"))
        .current_dir(workspace.path())
        .args(["help", "show"])
        .output()
        .unwrap();
    assert_eq!(help.status.code(), Some(0));
    assert!(!help.stdout.is_empty());
}

#[path = "cli_entry/multi_source.rs"]
mod multi_source;
