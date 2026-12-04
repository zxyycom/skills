use super::*;
use crate::{domains::decision::Definition, index::serialize_index};
#[test]
fn private_reactivate_moves_source_and_publishes_index() {
    let dir = tempfile::tempdir().unwrap();
    let collection = dir.path().join("decisions");
    std::fs::create_dir_all(collection.join("archive")).unwrap();
    let (text, index) = crate::mutations::tests::decision_fixture::sample(true);
    let id = crate::mutations::tests::decision_fixture::ID;
    let index_bytes = serialize_index(&index, &Definition).unwrap();
    std::fs::write(collection.join("archive/one.md"), text).unwrap();
    std::fs::write(collection.join("decision-index.json"), &index_bytes).unwrap();
    let root = crate::source::open_root(dir.path()).unwrap();
    let mut operation = ReactivateOperation {
        collection: RelativePath::new("decisions").unwrap(),
        index_path: RelativePath::new("decisions/decision-index.json").unwrap(),
        selector: "one".into(),
        alignment: Alignment::Aligned,
    };
    let result = crate::transaction::run_transaction(&root, &mut operation);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert!(result.committed && result.changed);
    assert!(!collection.join("archive/one.md").exists());
    assert!(collection.join("one.md").is_file());
    let index = std::fs::read(collection.join("decision-index.json")).unwrap();
    let parsed = crate::index::parse_index(&index, &Definition).unwrap();
    assert_eq!(parsed.index().entries[id].alignment, "aligned");
    assert_eq!(parsed.index().entries[id].status, "active");
}
