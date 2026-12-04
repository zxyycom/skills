use super::stage_decision_fixture::dr_index_for;
use super::*;

#[test]
fn decision_domain_reconciles_pending_locator_and_stages_selected_deletion() {
    use record_cli::{
        source::{RelativePath, open_root},
        stage::{StageScope, decision_scope::stage_decisions},
    };
    let doc = include_str!("../fixtures/git-stage/documents/decision.md");
    let retired = doc.replace("240229-record", "240229-retired");
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("head-old.md"), doc).unwrap();
    fs::write(root.join("retired.md"), &retired).unwrap();
    fs::write(root.join("unselected"), b"head unrelated\n").unwrap();
    fs::write(
        root.join("decision-index.json"),
        dr_index_for(&[
            ("240229-record", "head-old.md", doc),
            ("240229-retired", "retired.md", &retired),
        ]),
    )
    .unwrap();
    commit_fixture(root);

    fs::remove_file(root.join("head-old.md")).unwrap();
    fs::write(root.join("staged-old.md"), doc).unwrap();
    fs::write(root.join("unselected"), b"other pending\n").unwrap();
    let pending_index = dr_index_for(&[("240229-record", "staged-old.md", doc)]);
    fs::write(root.join("decision-index.json"), &pending_index).unwrap();
    git(root, &["add", "--all"]);

    fs::remove_file(root.join("retired.md")).unwrap();
    fs::remove_file(root.join("staged-old.md")).unwrap();
    fs::write(root.join("current.md"), doc).unwrap();
    let workspace_index = dr_index_for(&[("240229-record", "current.md", doc)]);
    fs::write(root.join("decision-index.json"), &workspace_index).unwrap();
    let stage = || {
        stage_decisions(
            &open_root(root).unwrap(),
            &RelativePath::new("decision-index.json").unwrap(),
            &["240229-record".into(), "240229-retired".into()],
            StageScope::Domain,
        )
    };
    stage().unwrap();
    assert!(
        git(
            root,
            &[
                "ls-files",
                "--stage",
                "-z",
                "--",
                "staged-old.md",
                "retired.md"
            ]
        )
        .is_empty()
    );
    assert_pending_blobs(
        root,
        &[
            ("current.md", doc.as_bytes()),
            ("decision-index.json", &pending_index),
            ("unselected", b"other pending\n"),
        ],
    );
    assert_eq!(
        fs::read(root.join("decision-index.json")).unwrap(),
        workspace_index
    );
}
