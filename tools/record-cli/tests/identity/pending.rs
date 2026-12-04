use super::*;

#[test]
fn decision_rename_rejects_collection_pending() {
    let (dir, root) = fixture();
    commit_fixture(dir.path());
    let mut operation = operation(Action::Rename {
        target: "new".into(),
        confirm_recorded: true,
    });
    std::fs::write(dir.path().join("decisions/note.txt"), "collection pending").unwrap();
    git(dir.path(), &["add", "decisions/note.txt"]);
    let before_index = std::fs::read(dir.path().join(".git/index")).unwrap();
    let original = dir.path().join("decisions/original.md");
    let before_source = std::fs::read(&original).unwrap();
    let out = transaction::run_transaction(&root, &mut operation);
    assert!(!out.committed && !out.changed);
    assert!(
        out.errors
            .iter()
            .any(|error| error.code == "decision-records.rename-pending-stage-conflict")
    );
    assert_eq!(std::fs::read(original).unwrap(), before_source);
    assert!(!dir.path().join("decisions/new.md").exists());
    assert_eq!(
        std::fs::read(dir.path().join(".git/index")).unwrap(),
        before_index
    );
}
