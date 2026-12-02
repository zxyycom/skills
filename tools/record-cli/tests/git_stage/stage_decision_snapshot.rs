use super::stage_decision_fixture::dr_index_for;
use super::*;

#[test]
fn decision_all_stages_combined_addition_update_and_deletion() {
    use record_cli::{
        source::{RelativePath, open_root},
        stage::{StageScope, decision_scope::stage_decisions},
    };
    // This fixture compares exact staged bytes, independent of checkout EOL.
    let a = include_str!("../fixtures/git-stage/documents/decision.md").replace("\r\n", "\n");
    let old = a
        .replace("240229-record", "240229-old")
        .replace("Old title", "Retired");
    let keep = a.replace("240229-record", "240229-keep");
    let dir = fixture_with_baseline(|root| {
        fs::write(root.join("keep.md"), &keep).unwrap();
        fs::write(root.join("record.md"), &a).unwrap();
        fs::write(root.join("old.md"), &old).unwrap();
        fs::write(
            root.join("decision-index.json"),
            dr_index_for(&[
                ("240229-record", "record.md", &a),
                ("240229-old", "old.md", &old),
                ("240229-keep", "keep.md", &keep),
            ]),
        )
        .unwrap();
    });
    let root = dir.path();
    fs::write(
        root.join("240229-staged.md"),
        b"---\nid: 240229-staged\n---\n",
    )
    .unwrap();
    git(root, &["add", "--", "240229-staged.md"]);
    fs::remove_file(root.join("240229-staged.md")).unwrap();
    let changed = a.replace("Old title", "Updated title");
    fs::remove_file(root.join("record.md")).unwrap();
    fs::write(
        root.join("invalid.md"),
        b"unselected content may be invalid",
    )
    .unwrap();
    let added = a
        .replace("240229-record", "240229-new")
        .replace("Old title", "New title");
    let keep_worktree = keep.replace("Old title", "Unselected worktree edit");
    fs::write(root.join("keep.md"), &keep_worktree).unwrap();
    fs::write(root.join("semantic-current.md"), &changed).unwrap();
    fs::write(root.join("new.md"), &added).unwrap();
    fs::remove_file(root.join("old.md")).unwrap();
    fs::write(
        root.join("decision-index.json"),
        dr_index_for(&[
            ("240229-record", "semantic-current.md", &changed),
            ("240229-new", "new.md", &added),
            ("240229-keep", "keep.md", &keep_worktree),
        ]),
    )
    .unwrap();
    stage_decisions(
        &open_root(root).unwrap(),
        &RelativePath::new("decision-index.json").unwrap(),
        &[
            "240229-record".into(),
            "240229-new".into(),
            "240229-old".into(),
            "240229-staged".into(),
        ],
        StageScope::All,
    )
    .unwrap();
    assert_pending_blobs(
        root,
        &[
            ("semantic-current.md", changed.as_bytes()),
            ("new.md", added.as_bytes()),
            ("keep.md", keep.as_bytes()),
            ("unselected", b"other pending\n"),
        ],
    );
    assert!(
        git(
            root,
            &[
                "ls-files",
                "--stage",
                "-z",
                "--",
                "old.md",
                "record.md",
                "invalid.md",
                "240229-staged.md"
            ]
        )
        .is_empty()
    );
    let index: serde_json::Value =
        serde_json::from_slice(&git(root, &["show", ":decision-index.json"])).unwrap();
    assert_eq!(index["entries"].as_object().unwrap().len(), 3);
    assert_eq!(index["entries"]["240229-keep"]["title"], "Old title");
    assert_eq!(
        fs::read(root.join("invalid.md")).unwrap(),
        b"unselected content may be invalid"
    );
    assert_eq!(index["entries"]["240229-record"]["title"], "Updated title");
    assert_eq!(
        index["entries"]["240229-record"]["sourcePath"],
        "semantic-current.md"
    );
    assert_eq!(index["entries"]["240229-new"]["title"], "New title");
    assert_eq!(index["entries"]["240229-new"]["status"], "active");
    assert_eq!(index["entries"]["240229-new"]["alignment"], "aligned");
    assert_eq!(
        index["entries"]["240229-new"]["relations"],
        serde_json::json!([])
    );
}
