//! The public binaries must validate the entire request before touching records.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

const DECISION: &str = env!("CARGO_BIN_EXE_decision-records");
const INVESTIGATION: &str = env!("CARGO_BIN_EXE_investigation-report");
const DOMAINS: [&str; 2] = [DECISION, INVESTIGATION];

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
    for bin in DOMAINS {
        let root = tempfile::tempdir().unwrap();
        let valid = if bin == DECISION {
            "  - {action: new, name: first, title: Title, purpose: Purpose, background: Background, decision: Decision, tags: [test]}\n"
        } else {
            "  - {action: new, name: first, title: Title, question: Question, tags: [test]}\n"
        };
        let bad_items = [
            "  - {action: rename, selector: first, to: next, unknown: true}\n",
            "  - {action: set-relations, sources: [{selector: first}]}\n",
            if bin == DECISION {
                "  - {action: new, name: other, title: Title, question: Question, tags: [test]}\n"
            } else {
                "  - {action: mark-aligned, selector: first}\n"
            },
        ];
        for bad in bad_items {
            let (code, value) = run(
                bin,
                root.path(),
                &format!("operations:\n{valid}{bad}"),
                &["--apply"],
            );
            assert_eq!(code, 2, "{value}");
            assert_eq!(value["command"], "batch");
            assert_eq!(value["ok"], false);
            assert_eq!(value["error"]["code"], "invalid-request");
            assert!(
                value["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("operation 2"),
                "{value}"
            );
            assert!(
                !root.path().join("docs").exists(),
                "invalid final item wrote earlier item"
            );
        }
        let invalid_new = if bin == DECISION {
            vec!["  - {action: new, name: other, title: abc, purpose: Purpose, background: Background, decision: Decision, tags: [test]}\n".to_owned()]
        } else {
            vec![
                "  - {action: new, name: other, title: \"first\\nsecond\", question: Question, tags: [test]}\n".to_owned(),
                "  - {action: new, name: other, title: \"first\\tsecond\", question: Question, tags: [test]}\n".to_owned(),
                "  - {action: new, name: other, title: Title, question: \"first\\rsecond\", tags: [test]}\n".to_owned(),
                format!("  - {{action: new, name: other, title: Title, question: Question, tags: [test], relations: [{{type: 补充, target: first, summary: '{}'}}]}}\n", "😀".repeat(41)),
            ]
        };
        for bad in invalid_new {
            let (code, response) = run(
                bin,
                root.path(),
                &format!("operations:\n{valid}{bad}"),
                &["--apply"],
            );
            assert_eq!(code, 2, "{response}");
            assert_eq!(response["error"]["code"], "invalid-request");
            assert!(
                response["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("operation 2"),
                "{response}"
            );
            assert!(!root.path().join("docs").exists());
        }
        let (code, response) = run(
            bin,
            root.path(),
            &format!("operations:\n{valid}---\noperations: []\n"),
            &["--apply"],
        );
        assert_eq!(code, 2, "{response}");
        assert_eq!(response["error"]["code"], "invalid-request");
        assert!(!root.path().join("docs").exists());
    }
}

#[test]
fn static_pass_does_not_check_existence_or_write_and_preflight_is_read_only() {
    for bin in DOMAINS {
        let root = tempfile::tempdir().unwrap();
        let yaml = "operations:\n  - {action: rename, selector: missing, to: next}\n";
        let (code, result) = run(bin, root.path(), yaml, &[]);
        assert_eq!(code, 0, "{result}");
        assert_eq!(result["result"]["status"], "static-passed");
        assert_eq!(result["result"]["operations"][0]["action"], "rename");
        assert!(!root.path().join("docs").exists());
        let (code, result) = run(bin, root.path(), yaml, &["--preflight"]);
        assert_eq!(code, 1, "{result}");
        assert!(!root.path().join("docs").exists());
        let multiple = "operations:\n  - {action: rename, selector: missing, to: next}\n  - {action: rename, selector: other, to: another}\n";
        let (code, _) = run(bin, root.path(), multiple, &["--preflight"]);
        assert_eq!(code, 2);
        let unsupported = "operations: [{action: discard, selector: missing}]";
        let (code, result) = run(bin, root.path(), unsupported, &["--preflight"]);
        assert_eq!(code, 2, "{result}");
        assert_eq!(result["error"]["code"], "invalid-request");
        assert!(!root.path().join("docs").exists());
    }
}

#[test]
fn removed_entries_and_conflicting_show_modes_are_usage_errors() {
    for bin in DOMAINS {
        let root = tempfile::tempdir().unwrap();
        let new = if bin == DECISION {
            vec![
                "new",
                "one",
                "--title",
                "Title",
                "--purpose",
                "Purpose",
                "--background",
                "Background",
                "--decision",
                "Decision",
                "--tag",
                "test",
            ]
        } else {
            vec![
                "new",
                "one",
                "--title",
                "Title",
                "--question",
                "Question",
                "--tag",
                "test",
            ]
        };
        let mut removed = vec![
            vec!["list"],
            vec!["search", "word"],
            vec!["candidates"],
            vec!["show-candidate", "one"],
            new,
            vec!["set-relations", "--source", "one", "--clear-relations"],
            vec!["rename", "one", "two"],
            vec!["discard", "one"],
        ];
        if bin == DECISION {
            removed.extend([
                vec!["evolve", "--successor", "aligned=one"],
                vec!["reactivate", "one", "--alignment", "aligned"],
            ]);
        }
        let check_invalid = |args: &[&str]| {
            let output = Command::new(bin)
                .current_dir(root.path())
                .args(args)
                .arg("--json")
                .output()
                .unwrap();
            assert_eq!(
                output.status.code(),
                Some(2),
                "{args:?}: {}",
                String::from_utf8_lossy(&output.stdout)
            );
            let response: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(response["ok"], false);
            assert_eq!(response["command"], args[0]);
            assert_eq!(response["error"]["code"], "invalid-arguments");
            response
        };
        for args in removed {
            let response = check_invalid(&args);
            assert!(
                response["error"]["message"]
                    .as_str()
                    .unwrap()
                    .ends_with(&format!("command: {}", args[0])),
                "{response}"
            );
        }
        for args in [
            vec!["show", "one", "--query", "word"],
            vec!["show", "--candidate", "--query", "word"],
            vec!["show", "one", "--limit", "1"],
        ] {
            check_invalid(&args);
        }
        assert!(!root.path().join("docs").exists());
    }
}

#[test]
fn apply_stops_after_failure_and_preserves_only_completed_operations() {
    for bin in DOMAINS {
        let root = tempfile::tempdir().unwrap();
        let creation = if bin == DECISION {
            "{action: new, name: first, title: Title, purpose: Purpose, background: Background, decision: Decision, tags: [test]}"
        } else {
            "{action: new, name: first, title: Title, question: Question, tags: [test], formed_at: '2026-11-06T00:00:00Z'}"
        };
        let last = creation.replace("name: first", "name: never");
        let yaml = format!(
            "operations:\n  - {creation}\n  - {{action: rename, selector: first, to: kept}}\n  - {{action: rename, selector: first, to: never}}\n  - {last}\n"
        );
        let (code, response) = run(bin, root.path(), &yaml, &["--apply"]);
        assert_eq!(code, 1, "{response}");
        assert_eq!(response["version"], 2);
        assert_eq!(response["command"], "batch");
        assert_eq!(response["ok"], false);
        assert_eq!(response["error"]["code"], "batch-stopped");
        assert_eq!(response["result"]["status"], "stopped");
        let rows = response["result"]["operations"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0]["index"], 1);
        assert_eq!(rows[0]["action"], "new");
        assert_eq!(rows[0]["status"], "applied");
        assert_eq!(rows[0]["result"]["created"], true);
        assert_eq!(rows[1]["index"], 2);
        assert_eq!(rows[1]["action"], "rename");
        assert_eq!(rows[1]["status"], "applied");
        assert_eq!(rows[1]["result"]["newName"], "kept");
        assert_eq!(rows[1]["result"]["committed"], true);
        assert_eq!(rows[2]["index"], 3);
        assert_eq!(rows[2]["action"], "rename");
        assert_eq!(rows[2]["status"], "failed");
        assert!(rows[2]["error"].is_object(), "{response}");
        assert_eq!(rows[3]["index"], 4);
        assert_eq!(rows[3]["action"], "new");
        assert_eq!(rows[3]["status"], "not-executed");
        let docs = root.path().join(if bin == DECISION {
            "docs/decisions"
        } else {
            "docs/investigations"
        });
        let paths = fs::read_dir(docs)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        assert!(paths.iter().any(|p| p.contains("kept")), "{paths:?}");
        assert!(!paths.iter().any(|p| p.contains("first")), "{paths:?}");
        assert!(!paths.iter().any(|p| p.contains("never")), "{paths:?}");
        assert!(
            !paths.iter().any(|p| p.ends_with("-index.json")),
            "{paths:?}"
        );
    }
}

#[test]
fn decision_new_date_mismatch_reports_known_zero_writes() {
    let root = tempfile::tempdir().unwrap();
    let request = "operations: [{action: new, name: 000101-example, title: Title, purpose: Purpose, background: Background, decision: Decision, tags: [test]}]";
    let (code, checked) = run(DECISION, root.path(), request, &[]);
    assert_eq!(code, 0, "{checked}");
    let (code, response) = run(DECISION, root.path(), request, &["--apply"]);
    assert_eq!(code, 1, "{response}");
    let row = &response["result"]["operations"][0];
    assert_eq!(row["status"], "failed");
    assert!(row["error"].is_object());
    assert_eq!(row["result"]["status"], "error");
    assert_eq!(row["result"]["changed"], false);
    assert_eq!(row["result"]["committed"], false);
    assert_eq!(row["result"]["writtenPaths"], serde_json::json!([]));
    assert_eq!(row["result"]["unknownPaths"], serde_json::json!([]));
    assert!(!root.path().join("docs").exists());
}

#[test]
fn successful_rename_preflight_keeps_candidate_bytes_and_path_unchanged() {
    for (bin, yaml, directory) in [
        (
            DECISION,
            "operations:\n  - {action: new, name: first, title: Title, purpose: Purpose, background: Background, decision: Decision, tags: [test]}\n",
            "docs/decisions",
        ),
        (
            INVESTIGATION,
            "operations:\n  - {action: new, name: first, title: Title, question: Question, tags: [test], formed_at: '2026-11-06T00:00:00Z'}\n",
            "docs/investigations",
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        let (code, created) = run(bin, root.path(), yaml, &["--apply"]);
        assert_eq!(code, 0, "{created}");
        let dir = root.path().join(directory);
        let files = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect::<Vec<_>>();
        assert_eq!(files.len(), 1);
        let bytes = fs::read(&files[0]).unwrap();
        let (code, preview) = run(
            bin,
            root.path(),
            "operations:\n  - {action: rename, selector: first, to: next}\n",
            &["--preflight"],
        );
        assert_eq!(code, 0, "{preview}");
        assert_eq!(preview["command"], "batch");
        assert_eq!(preview["ok"], true);
        assert_eq!(preview["result"]["status"], "preflight");
        assert_eq!(preview["result"]["operations"][0]["status"], "preflight");
        assert_eq!(
            preview["result"]["operations"][0]["result"]["changed"],
            false
        );
        assert_eq!(fs::read(&files[0]).unwrap(), bytes);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    }
}
