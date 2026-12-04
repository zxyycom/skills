use super::*;

#[test]
fn investigation_check_cli_keeps_aggregated_diagnostics_and_partial_scope() {
    use std::{fs, process::Command};
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("docs/investigations");
    fs::create_dir_all(&dir).unwrap();
    for id in ["260101-one", "260102-two"] {
        fs::write(
            dir.join(format!("{id}.md")),
            format!("---\ntitle: \"Title\"\nid: \"{id}\"\n---\ninvalid body\n"),
        )
        .unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_investigation-report"))
        .args(["check", "--json", "--root", root.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["ok"], false);
    assert_eq!(value["diagnostics"].as_array().unwrap().len(), 2);
    assert_eq!(value["result"]["scope"], "partial");
    assert_eq!(value["result"]["indexChecked"], false);
}

#[test]
fn investigation_sync_index_rejects_source_bom() {
    use std::{fs, process::Command};
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("docs/investigations");
    fs::create_dir_all(&dir).unwrap();
    let source = include_str!("../fixtures/investigation-same.md");
    let path = dir.join("same.md");
    let index = dir.join("investigation-index.json");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_investigation-report"))
            .args(["sync-index", "--json"])
            .current_dir(root.path())
            .output()
            .unwrap()
    };
    let with_bom = format!("\u{feff}{source}");
    fs::write(&path, &with_bom).unwrap();
    let refused = run();
    assert!(!refused.status.success());
    let body: Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(body["ok"], false);
    assert_eq!(fs::read_to_string(&path).unwrap(), with_bom);
    assert!(!index.exists());

    fs::write(&path, source).unwrap();
    let accepted = run();
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stdout)
    );
    assert!(index.is_file());
}
