use super::*;

#[test]
fn decision_domain_preserves_unreadable_pending_index() {
    use super::stage_decision_fixture::dr_index_for;
    use record_cli::{
        source::{RelativePath, open_root},
        stage::{StageScope, decision_scope::stage_decisions},
    };
    let old = include_str!("../fixtures/git-stage/documents/decision.md");
    let new = old.replace("Old title", "New title");
    let dir = fixture_with_baseline(|root| {
        fs::write(root.join("record.md"), old).unwrap();
        fs::write(
            root.join("decision-index.json"),
            dr_index_for(&[("240229-record", "record.md", old)]),
        )
        .unwrap();
    });
    let root = dir.path();
    let index = "decision-index.json";
    fs::write(root.join(index), b"bad pending index").unwrap();
    git(root, &["add", "--", index]);
    let oid = git(root, &["rev-parse", ":decision-index.json"]);
    let id = std::str::from_utf8(&oid).unwrap().trim();
    fs::remove_file(root.join(".git/objects").join(&id[..2]).join(&id[2..])).unwrap();
    fs::write(root.join("record.md"), &new).unwrap();
    fs::write(
        root.join(index),
        dr_index_for(&[("240229-record", "record.md", &new)]),
    )
    .unwrap();

    let result = stage_decisions(
        &open_root(root).unwrap(),
        &RelativePath::new(index).unwrap(),
        &["240229-record".into()],
        StageScope::Domain,
    )
    .unwrap();
    assert_eq!(result.caller_owned_paths, [PathBuf::from(index)]);
    assert_eq!(result.changed_paths, [PathBuf::from("record.md")]);
    assert_pending_blobs(
        root,
        &[
            ("record.md", new.as_bytes()),
            ("unselected", b"other pending\n"),
        ],
    );
    assert_eq!(git(root, &["rev-parse", ":decision-index.json"]), oid);
}
