use super::*;
use crate::source;
use crate::source_revision::fingerprint;
use crate::{
    index::{self, IndexV4, Revision, build_index, serialize_index},
    source_revision::metadata_fingerprint,
};
#[test]
fn selected_sync_preserves_unrelated_source_and_requires_old_owner_absence() {
    let dir = tempfile::tempdir().unwrap();
    let collection = dir.path().join("investigations");
    std::fs::create_dir_all(collection.join("_resources")).unwrap();
    let a = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/investigation-same.md"
    ))
    .to_owned();
    let b = a
        .replace("260828-same", "260827-other")
        .replace("2026-08-28", "2026-08-27");
    let state_a = domains::investigation::parse_established(a.as_bytes(), "260828-same", "same.md")
        .unwrap()
        .state;
    let state_b =
        domains::investigation::parse_established(b.as_bytes(), "260827-other", "other.md")
            .unwrap()
            .state;
    let revision_b = fingerprint(Domain::Investigation, "260827-other", "other.md", &b);
    let index = build_index(
        IndexV4 {
            schema_version: 4,
            namespace: "investigations".into(),
            definition_version: 11,
            metadata: serde_json::json!({}),
            source_revision: Revision {
                metadata: metadata_fingerprint(Domain::Investigation),
                entries: BTreeMap::from([
                    (
                        "260828-same".into(),
                        fingerprint(Domain::Investigation, "260828-same", "same.md", &a),
                    ),
                    ("260827-other".into(), revision_b.clone()),
                ]),
            },
            entries: BTreeMap::from([
                ("260828-same".into(), state_a),
                ("260827-other".into(), state_b.clone()),
            ]),
        },
        &Definition,
    )
    .unwrap();
    std::fs::write(collection.join("same.md"), format!("{a}\nSelected edit.\n")).unwrap();
    std::fs::write(
        collection.join("other.md"),
        format!("{b}\nUnselected edit.\n"),
    )
    .unwrap();
    std::fs::write(
        collection.join("investigation-index.json"),
        serialize_index(&index, &Definition).unwrap(),
    )
    .unwrap();
    let root = source::open_root(dir.path()).unwrap();
    let mut operation = SelectedInvestigationSyncOperation::new(
        "investigations".into(),
        vec!["260828-same".into()],
    );
    let result = crate::transaction::run_transaction(&root, &mut operation);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert!(result.changed && result.committed);
    let loaded = index::parse_index(
        &std::fs::read(collection.join("investigation-index.json")).unwrap(),
        &Definition,
    )
    .unwrap();
    assert_eq!(
        loaded.index().source_revision.entries["260827-other"],
        revision_b
    );
    assert_eq!(loaded.index().entries["260827-other"], state_b);
    let index_path = collection.join("investigation-index.json");
    let published = std::fs::read(&index_path).unwrap();
    std::fs::remove_file(collection.join("same.md")).unwrap();
    std::fs::create_dir(collection.join("_resources/260828-same")).unwrap();
    assert_eq!(
        operation.preflight(&root).unwrap_err().code,
        "resource-owner-present"
    );
    assert_eq!(std::fs::read(index_path).unwrap(), published);
}
