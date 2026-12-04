use super::*;
use std::fs;

fn git(root: &std::path::Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn recorded_discard_confirmation_does_not_confirm_unrecorded_relation_history() {
    let dir = tempfile::tempdir().unwrap();
    let collection = dir.path().join("decisions");
    fs::create_dir(&collection).unwrap();
    let root = open_root(dir.path()).unwrap();
    fs::write(
        collection.join("discard.md"),
        candidate("261105-discard", "[]"),
    )
    .unwrap();
    assert_eq!(
        run_transaction(&root, &mut operation("discard")).status,
        TxStatus::Ok
    );
    let index_path = collection.join("decision-index.json");
    let recorded_index = fs::read(&index_path).unwrap();
    fs::write(collection.join("prior.md"), candidate("261105-prior", "[]")).unwrap();
    assert_eq!(
        run_transaction(&root, &mut operation("prior")).status,
        TxStatus::Ok
    );
    let index = fs::read(&index_path).unwrap();

    // Only discard is recorded; prior exists solely in the current collection.
    fs::write(&index_path, recorded_index).unwrap();
    git(dir.path(), &["init", "-q"]);
    git(
        dir.path(),
        &[
            "add",
            "decisions/discard.md",
            "decisions/decision-index.json",
        ],
    );
    git(
        dir.path(),
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "maintenance.auto=false",
            "-c",
            "core.hooksPath=.git/fixture-hooks",
            "-c",
            "commit.gpgSign=false",
            "commit",
            "-qm",
            "baseline",
        ],
    );
    fs::write(&index_path, &index).unwrap();
    fs::write(
        collection.join("next.md"),
        candidate("261106-next", "\n  - type: 修订\n    target: 261105-prior"),
    )
    .unwrap();
    let mut op = operation("next");
    op.publish_only = false;
    op.discard = Some("discard".into());
    op.delete_recorded = true;
    let error = preflight(&root, &mut op)
        .err()
        .expect("unrecorded predecessor requires separate confirmation");
    assert!(
        error.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "decision-records.unrecorded-history"
                && diagnostic.target.as_deref() == Some("Decision history for 261105-prior")
        }),
        "{error:?}"
    );
    assert_eq!(fs::read(&index_path).unwrap(), index);
    assert!(collection.join("discard.md").exists());
    assert!(collection.join("prior.md").exists());
    op.keep_unrecorded_history = true;
    let plan = preflight(&root, &mut op).unwrap().value;
    assert_eq!(plan.discarded.as_deref(), Some("261105-discard"));
    assert_eq!(plan.archived, ["261105-prior"]);
}
