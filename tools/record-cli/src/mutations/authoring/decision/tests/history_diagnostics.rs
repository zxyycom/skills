use super::*;
use crate::transaction::{TxStatus, preflight};
use std::path::Path;

fn git(root: &Path, args: &[&str]) {
    let result = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}
fn publish_old(root: &crate::source::Root, collection: &Path) {
    std::fs::write(collection.join("old.md"), candidate("261105-old", "[]")).unwrap();
    let result = run_transaction(root, &mut operation("old"));
    assert_eq!(result.status, TxStatus::Ok, "{:?}", result.errors);
}
fn commit(root: &Path) {
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-qm",
            "baseline",
        ],
    );
}
#[test]
fn explicitly_confirmed_unrecorded_predecessor_is_archived() {
    let dir = tempfile::tempdir().unwrap();
    let collection = dir.path().join("decisions");
    std::fs::create_dir(&collection).unwrap();
    git(dir.path(), &["init", "-q"]);
    let root = crate::source::open_root(dir.path()).unwrap();
    publish_old(&root, &collection);
    std::fs::write(
        collection.join("new.md"),
        candidate(
            "261106-new",
            "\n  - type: 修订\n    target: 261105-old\n    summary: Reason",
        ),
    )
    .unwrap();
    let mut confirmed = operation("new");
    confirmed.keep_unrecorded_history = true;
    let outcome = run_transaction(&root, &mut confirmed);
    assert!(
        outcome.committed && outcome.errors.is_empty(),
        "{:?}",
        outcome.errors
    );
    assert!(!collection.join("old.md").exists());
    assert!(collection.join("archive/old.md").exists());
    let index: serde_json::Value =
        serde_json::from_slice(&std::fs::read(collection.join("decision-index.json")).unwrap())
            .unwrap();
    assert_eq!(index["entries"]["261105-old"]["status"], "archived");
    assert_eq!(
        index["entries"]["261106-new"]["relations"][0]["target"],
        "261105-old"
    );
}

#[test]
fn recorded_discard_requires_specific_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let collection = dir.path().join("decisions");
    std::fs::create_dir(&collection).unwrap();
    git(dir.path(), &["init", "-q"]);
    let root = crate::source::open_root(dir.path()).unwrap();
    publish_old(&root, &collection);
    commit(dir.path());
    std::fs::write(collection.join("new.md"), candidate("261106-new", "[]")).unwrap();
    let mut op = operation("new");
    op.publish_only = false;
    op.discard = Some("261105-old".into());
    let before = std::fs::read(collection.join("old.md")).unwrap();
    let error = preflight(&root, &mut op).err().unwrap();
    assert_eq!(error.code, "history-confirmation");
    let diagnostic = &error.diagnostics[0];
    assert_eq!(
        diagnostic.target.as_deref(),
        Some("Decision history for 261105-old")
    );
    assert!(
        diagnostic
            .recovery
            .as_deref()
            .unwrap()
            .contains("delete_recorded: true")
    );
    assert_eq!(std::fs::read(collection.join("old.md")).unwrap(), before);
}
