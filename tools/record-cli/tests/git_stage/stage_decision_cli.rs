use super::stage_decision_fixture::dr_index_for;
use super::*;

#[test]
fn decision_stage_cli_rejects_invalid_scope_and_duplicate_selectors() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("workspace");
    fs::create_dir(&missing).unwrap();
    let run = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_decision-records"))
            .args(["stage"])
            .args(args)
            .arg("--root")
            .arg(&missing)
            .args(["--decisions-dir", "records", "--json"])
            .output()
            .unwrap()
    };
    for args in [
        vec!["240229-record", "--scope", "everything"],
        vec!["240229-record", "240229-record"],
    ] {
        let output = run(&args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "args={args:?} stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(fs::read_dir(&missing).unwrap().next().is_none());
    }
}

#[test]
fn decision_cli_stages_only_selected_projection_in_unborn_repository() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q"]);
    fs::create_dir(root.join("records")).unwrap();
    let doc = include_str!("../fixtures/git-stage/documents/decision.md");
    let other = doc.replace("240229-record", "240229-other");
    fs::write(root.join("records/record.md"), doc).unwrap();
    fs::write(root.join("records/other.md"), &other).unwrap();
    fs::write(
        root.join("records/decision-index.json"),
        dr_index_for(&[
            ("240229-record", "record.md", doc),
            ("240229-other", "other.md", &other),
        ]),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_decision-records"))
        .args(["stage", "record.MD", "--scope", "index", "--root"])
        .arg(root)
        .args(["--decisions-dir", "records", "--json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let response: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(response["result"]["scope"], "index");
    assert_eq!(
        git(
            root,
            &[
                "ls-files",
                "--stage",
                "--",
                "records/record.md",
                "records/other.md"
            ]
        ),
        b""
    );
    let pending_index = git(root, &["show", ":records/decision-index.json"]);
    let index: serde_json::Value = serde_json::from_slice(&pending_index).unwrap();
    assert!(index["entries"].get("240229-record").is_some());
    assert!(index["entries"].get("240229-other").is_none());

    let domain = Command::new(env!("CARGO_BIN_EXE_decision-records"))
        .args(["stage", "record.MD", "--scope", "domain", "--root"])
        .arg(root)
        .args(["--decisions-dir", "records", "--json"])
        .output()
        .unwrap();
    assert!(
        domain.status.success(),
        "{}",
        String::from_utf8_lossy(&domain.stdout)
    );
    let response: serde_json::Value = serde_json::from_slice(&domain.stdout).unwrap();
    assert_eq!(response["result"]["scope"], "domain");
    assert_pending_blobs(
        root,
        &[
            ("records/record.md", doc.as_bytes()),
            ("records/decision-index.json", &pending_index),
        ],
    );
    assert!(git(root, &["ls-files", "--", "records/other.md"]).is_empty());
}
