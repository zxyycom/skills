use super::*;

#[test]
fn creation_does_not_overwrite_existing_candidate() {
    let fixture = tempfile::tempdir().unwrap();
    std::fs::create_dir(fixture.path().join("records")).unwrap();
    let root = open_root(fixture.path()).unwrap();
    let collection = RelativePath::new("records").unwrap();
    let mut op = NewOperation::at(
        collection.clone(),
        "example".into(),
        decision(),
        "2026-11-06T12:00:00Z".into(),
    )
    .unwrap();
    let first = run_transaction(&root, &mut op);
    assert_eq!(first.status, TxStatus::Ok, "{:?}", first.errors);
    assert!(first.committed);
    let candidate = fixture.path().join("records/261106-example.md");
    let original = std::fs::read(&candidate).unwrap();
    assert!(
        std::str::from_utf8(&original)
            .unwrap()
            .contains("status: candidate")
    );
    let second = run_transaction(&root, &mut op);
    assert_eq!(second.status, TxStatus::Error);
    assert!(!second.committed);
    assert_eq!(std::fs::read(candidate).unwrap(), original);
}
