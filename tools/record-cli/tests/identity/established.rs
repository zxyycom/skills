use super::*;

#[test]
fn decision_rename_rewrites_index_visible_referrer_and_rejects_stale_source() {
    let (dir, root) = fixture();
    let base = dir.path().join("decisions");
    std::fs::create_dir(base.join("archive")).unwrap();
    let original = std::fs::read_to_string(base.join("original.md"))
        .unwrap()
        .replace("status: active", "status: archived");
    std::fs::remove_file(base.join("original.md")).unwrap();
    std::fs::write(base.join("archive/original.md"), &original).unwrap();
    let referring = original
        .replace("261106-original", "261107-referrer")
        .replace("status: archived", "status: active")
        .replace("2026-11-06T12:00:00Z", "2026-11-07T12:00:00Z")
        .replace(
            "relations: []",
            "relations:\n  - type: 修订\n    target: 261106-original\n    summary: Reason",
        );
    std::fs::write(base.join("referrer.md"), &referring).unwrap();
    let entries = BTreeMap::from([
        (
            "261106-original".into(),
            decision::parse_established(
                original.as_bytes(),
                "261106-original",
                "archive/original.md",
            )
            .unwrap()
            .state,
        ),
        (
            "261107-referrer".into(),
            decision::parse_established(referring.as_bytes(), "261107-referrer", "referrer.md")
                .unwrap()
                .state,
        ),
    ]);
    let revisions = BTreeMap::from([
        (
            "261106-original".into(),
            source_revision::fingerprint(
                Domain::Decision,
                "261106-original",
                "archive/original.md",
                &original,
            ),
        ),
        (
            "261107-referrer".into(),
            source_revision::fingerprint(
                Domain::Decision,
                "261107-referrer",
                "referrer.md",
                &referring,
            ),
        ),
    ]);
    let baseline = index::build_index(
        IndexV4 {
            schema_version: 4,
            namespace: "decisions".into(),
            definition_version: 11,
            metadata: serde_json::json!({}),
            source_revision: Revision {
                metadata: source_revision::metadata_fingerprint(Domain::Decision),
                entries: revisions,
            },
            entries,
        },
        &Definition,
    )
    .unwrap();
    std::fs::write(
        base.join("decision-index.json"),
        index::serialize_index(&baseline, &Definition).unwrap(),
    )
    .unwrap();
    let mut op = operation(Action::Rename {
        target: "new".into(),
        confirm_recorded: false,
    });
    let index_path = base.join("decision-index.json");
    let before = std::fs::read(&index_path).unwrap();
    let stale = format!("{referring}\nconcurrent");
    std::fs::write(base.join("referrer.md"), &stale).unwrap();
    let rejected = transaction::run_transaction(&root, &mut op);
    assert!(!rejected.committed && !rejected.changed);
    assert!(
        rejected
            .errors
            .iter()
            .any(|error| error.code == "reference-stale"
                && error.message.contains("261107-referrer")),
        "{:?}",
        rejected.errors
    );
    assert_eq!(std::fs::read(&index_path).unwrap(), before);
    assert_eq!(
        std::fs::read_to_string(base.join("referrer.md")).unwrap(),
        stale
    );
    assert!(!base.join("archive/new.md").exists());
    assert_eq!(
        std::fs::read_to_string(base.join("archive/original.md")).unwrap(),
        original
    );
    std::fs::write(base.join("referrer.md"), &referring).unwrap();
    let result = transaction::run_transaction(&root, &mut op);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert!(result.committed);
    let actual = std::fs::read_to_string(base.join("referrer.md")).unwrap();
    assert!(actual.contains("261106-new"));
    assert!(!actual.contains("261106-original"));
    assert!(base.join("archive/new.md").exists());
    let bytes = std::fs::read(index_path).unwrap();
    let snapshot = index::parse_index(&bytes, &Definition).unwrap();
    assert_eq!(
        snapshot.index().entries["261107-referrer"].relations[0].target,
        "261106-new"
    );
}
