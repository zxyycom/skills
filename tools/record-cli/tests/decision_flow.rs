use record_cli::{
    domains::decision::Definition,
    index::parse_index,
    mutations::{
        authoring::decision::DecisionEvolutionOperation,
        contract::{Alignment, DecisionRelationOverride, Successor},
    },
    source::{RelativePath, open_root},
    source_revision::{Domain, fingerprint},
    transaction::{TxStatus, run_transaction},
};

#[test]
fn publish_flow_yaml_preserves_untouched_bytes_and_indexes_actual_output() {
    let workspace = tempfile::tempdir().unwrap();
    let collection = workspace.path().join("decisions");
    std::fs::create_dir(&collection).unwrap();
    let source = "\u{feff}---\r\n{title: Example title, id: 261106-one, status: candidate, alignment: null, createdAt: null, purpose: Some purpose, background: Some background, decision: Some decision, tags: [test], relations: []}\r\n---\r\n\r\n## 目的\r\n目的\r\n## 背景\r\n背景\r\n## 决策\r\n- 采用: 方案\r\n";
    std::fs::write(collection.join("one.md"), source).unwrap();
    let root = open_root(workspace.path()).unwrap();
    let mut operation = DecisionEvolutionOperation {
        collection: RelativePath::new("decisions").unwrap(),
        successors: vec![Successor {
            selector: "261106-one".into(),
            alignment: Alignment::Unaligned,
        }],
        relations: DecisionRelationOverride::Preserve,
        discard: None,
        delete_recorded: false,
        keep_unrecorded_history: false,
        publish_only: true,
        timestamp: "2026-11-06T12:00:00Z".into(),
    };
    let result = run_transaction(&root, &mut operation);
    assert_eq!(result.status, TxStatus::Ok, "{:?}", result.errors);
    assert!(result.committed);
    let output = std::fs::read_to_string(collection.join("one.md")).unwrap();
    let expected = source
        .replace("status: candidate", "status: active")
        .replace("alignment: null", "alignment: unaligned")
        .replace("createdAt: null", "createdAt: 2026-11-06T12:00:00Z");
    assert_eq!(output, expected);
    let index = parse_index(
        &std::fs::read(collection.join("decision-index.json")).unwrap(),
        &Definition,
    )
    .unwrap();
    assert_eq!(
        index.index().source_revision.entries["261106-one"],
        fingerprint(Domain::Decision, "261106-one", "one.md", &output)
    );
}
