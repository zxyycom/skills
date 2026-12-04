use super::*;
fn git(root: &Path, args: &[&str]) {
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
fn missing_history_index_does_not_hide_committed_sources() {
    let dir = tempfile::tempdir().unwrap();
    let collection = dir.path().join("decisions");
    std::fs::create_dir(&collection).unwrap();
    let root = crate::source::open_root(dir.path()).unwrap();
    let rel = RelativePath::new("decisions").unwrap();
    let selected = BTreeMap::from([("250102-one".into(), "one.md".into())]);
    git(dir.path(), &["init", "-q"]);
    std::fs::write(collection.join("one.md"), "---\nid: 250102-one\n---\n").unwrap();
    git(dir.path(), &["add", "decisions/one.md"]);
    git(
        dir.path(),
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-qm",
            "fixture",
        ],
    );
    assert!(matches!(
        capture_history(&root, &rel, &selected),
        Err(HistoryError::MissingIndexWithSources)
    ));
}
