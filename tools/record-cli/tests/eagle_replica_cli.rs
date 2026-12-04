use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn run(home: &Path, fixed_id: Option<&str>, args: &[&str], status: i32) -> Value {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_resource-records"));
    cmd.env("HOME", home)
        .env("LOCALAPPDATA", home)
        .env_remove("RESOURCE_RECORDS_EAGLE_TRIAL_LIBRARY")
        .env_remove("RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID")
        .args(["--json", "--adapter", "eagle", "--library"])
        .arg(home.join("not-opened.library"))
        .args(["--library-id", "demo", "--index-path"])
        .arg(home.join("main.json"))
        .args(args);
    if let Some(value) = fixed_id {
        cmd.env("RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID", value);
    }
    let out = cmd.output().unwrap();
    assert_eq!(out.status.code(), Some(status), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["ok"], status == 0);
    result
}

#[test]
fn explicit_replica_cli_requires_fixed_binding_and_refuses_sync_without_a_writable_session() {
    let root = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let main = root.path().join("main.json");
    let bytes = json!({"schemaVersion":2,"libraryId":"demo","idHighWater":0,
      "resources":[],"relations":[],"receipts":{},"currentByLineage":{}})
    .to_string();
    fs::write(&main, &bytes).unwrap();
    let no_id = run(root.path(), None, &["restore"], 1);
    assert_eq!(no_id["error"]["code"], "index-required");
    let result = run(root.path(), Some("FIXED"), &["sync"], 1);
    assert_eq!(result["error"]["code"], "replica-incomplete");
    assert_eq!(result["result"]["index"]["status"], "notInvoked");
    assert_eq!(result["result"]["display"]["status"], "notAttempted");
    assert_eq!(fs::read_to_string(&main).unwrap(), bytes);
    assert!(!root.path().join("not-opened.library").exists());
}

#[test]
fn replica_cli_validates_independent_submit_confirm_and_display_intent() {
    let root = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let digest = "a".repeat(64);
    for args in [
        vec!["sync", "--confirm", "--display"],
        vec!["sync", "--display", "--expected-target-sha256", &digest],
        vec!["sync", "--confirm", "--expected-target-sha256", &digest],
    ] {
        let result = run(root.path(), Some("FIXED"), &args, 2);
        assert!(
            result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("mutually exclusive")
        );
    }
    for flag in ["--confirm", "--display"] {
        let result = run(root.path(), Some("FIXED"), &["sync", flag], 1);
        assert!(
            result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("no pending or previously confirmed snapshot")
        );
    }
    assert!(!root.path().join("main.json").exists());
}
