use super::*;
use std::fs;

#[cfg(unix)]
#[test]
fn reactivate_rejects_archive_parent_symlink_without_external_write() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let collection = dir.path().join("decisions");
    fs::create_dir(&collection).unwrap();
    let root = open_root(dir.path()).unwrap();
    fs::write(collection.join("old.md"), candidate("261105-old", "[]")).unwrap();
    assert_eq!(
        run_transaction(&root, &mut operation("old")).status,
        TxStatus::Ok
    );
    fs::write(
        collection.join("next.md"),
        candidate("261106-next", "\n  - type: 修订\n    target: 261105-old"),
    )
    .unwrap();
    assert_eq!(
        run_transaction(&root, &mut operation("next")).status,
        TxStatus::Ok
    );
    let outside = tempfile::tempdir().unwrap();
    let saved = outside.path().join("saved");
    fs::rename(collection.join("archive"), &saved).unwrap();
    symlink(&saved, collection.join("archive")).unwrap();
    let old = saved.join("old.md");
    let before = fs::read(&old).unwrap();
    let index = fs::read(collection.join("decision-index.json")).unwrap();
    let request = tempfile::NamedTempFile::new().unwrap();
    fs::write(
        request.path(),
        r#"operations: [{action: reactivate, selector: old, alignment: unaligned}]"#,
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_decision-records"))
        .arg("batch")
        .arg("--request-file")
        .arg(request.path())
        .args([
            "--apply",
            "--root",
            dir.path().to_str().unwrap(),
            "--decisions-dir",
            "decisions",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let body: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(body["error"]["code"], "batch-stopped");
    assert_eq!(
        body["result"]["operations"][0]["error"]["code"],
        "source-read"
    );
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("outside of the filesystem")
    );
    assert_eq!(fs::read(&old).unwrap(), before);
    assert_eq!(
        fs::read(collection.join("decision-index.json")).unwrap(),
        index
    );
    assert!(
        fs::symlink_metadata(collection.join("archive"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
}
