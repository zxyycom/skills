//! The public binaries must validate the entire request before touching records.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

const DECISION: &str = env!("CARGO_BIN_EXE_decision-records");
const INVESTIGATION: &str = env!("CARGO_BIN_EXE_investigation-report");

fn run(bin: &str, root: &Path, yaml: &str, mode: &[&str]) -> (i32, Value) {
    let request = root.join("request.yaml");
    fs::write(&request, yaml).unwrap();
    let output = Command::new(bin)
        .arg("batch")
        .arg("--request-file")
        .arg(&request)
        .args(mode)
        .arg("--root")
        .arg(root)
        .arg("--json")
        .output()
        .unwrap();
    let json = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&output.stdout)));
    (output.status.code().unwrap(), json)
}

#[test]
fn static_validation_rejects_entire_request_without_creating_records() {
    let root = tempfile::tempdir().unwrap();
    let request = "operations: [
  {action: new, name: first, title: Title, purpose: Purpose, background: Background, decision: Decision, tags: [test]},
  {action: rename, selector: first, to: next, unknown: true}
]";
    let (code, output) = run(DECISION, root.path(), request, &["--apply"]);
    assert_eq!(code, 2, "{output}");
    assert_eq!(output["error"]["code"], "invalid-request");
    assert!(
        output["error"]["message"]
            .as_str()
            .unwrap()
            .contains("operation 2"),
        "{output}"
    );
    assert!(!root.path().join("docs").exists());
}

const CREATION: &str = "{action: new, name: first, title: Title, question: Question, tags: [test], formed_at: '2026-11-06T00:00:00Z'}";

#[test]
fn apply_stops_after_failure_and_preserves_only_completed_operations() {
    let root = tempfile::tempdir().unwrap();
    let last = CREATION.replace("name: first", "name: never");
    let yaml = format!(
        "operations:
  - {CREATION}
  - {{action: rename, selector: first, to: kept}}
  - {{action: rename, selector: first, to: never}}
  - {last}
"
    );
    let (code, response) = run(INVESTIGATION, root.path(), &yaml, &["--apply"]);
    assert_eq!(code, 1, "{response}");
    assert_eq!(response["error"]["code"], "batch-stopped");
    let rows = response["result"]["operations"].as_array().unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| row["status"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["applied", "applied", "failed", "not-executed"]
    );
    let files = fs::read_dir(root.path().join("docs/investigations"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    let [remaining] = files.as_slice() else {
        panic!("expected just the renamed candidate: {files:?}");
    };
    let text = fs::read_to_string(remaining).unwrap();
    assert_eq!(
        record_cli::domains::investigation::candidate_header(&text)
            .unwrap()
            .as_deref(),
        Some("261106-kept")
    );
}

#[test]
fn successful_rename_preflight_keeps_candidate_bytes_and_path_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let (code, created) = run(
        INVESTIGATION,
        root.path(),
        &format!("operations: [{CREATION}]"),
        &["--apply"],
    );
    assert_eq!(code, 0, "{created}");
    let dir = root.path().join("docs/investigations");
    let path = fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
    let bytes = fs::read(&path).unwrap();
    let (code, preview) = run(
        INVESTIGATION,
        root.path(),
        "operations: [{action: rename, selector: first, to: next}]",
        &["--preflight"],
    );
    assert_eq!(code, 0, "{preview}");
    assert_eq!(preview["result"]["operations"][0]["status"], "preflight");
    assert_eq!(fs::read(path).unwrap(), bytes);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
}
