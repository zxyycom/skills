use super::*;
use stage_investigation_fixture::{Report, report_index};

#[test]
fn investigation_index_scope_preserves_unselected_pending_projection() {
    use record_cli::{
        domains::investigation,
        source::{RelativePath, open_root},
        stage::index_scope::stage_index,
    };
    use serde_json::Value;
    let index = |alpha, beta| {
        let projection = |id, path, title| Report {
            id,
            path,
            title,
            markdown: "",
            resources: &[],
        };
        report_index(&[
            projection("240229-alpha", "alpha.md", alpha),
            projection("240229-beta", "beta.md", beta),
        ])
    };
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("investigation-index.json"),
        index("head-a", "head-b"),
    )
    .unwrap();
    fs::write(root.join("unselected"), b"head unrelated\n").unwrap();
    commit_fixture(root);

    fs::remove_file(root.join("unselected")).unwrap();
    fs::write(
        root.join("investigation-index.json"),
        index("head-a", "pending-b"),
    )
    .unwrap();
    git(root, &["add", "--all"]);
    fs::write(root.join("unselected"), b"other pending\n").unwrap();
    let workspace = index("work-a", "work-b");
    fs::write(root.join("investigation-index.json"), &workspace).unwrap();
    fs::write(
        root.join("alpha.md"),
        b"working report is not a publishable document",
    )
    .unwrap();
    let result = stage_index(
        &open_root(root).unwrap(),
        &RelativePath::new("investigation-index.json").unwrap(),
        &investigation::Definition,
        &["alpha".into()],
        |state| &state.name,
    )
    .unwrap();
    assert_eq!(result.selected_ids, ["240229-alpha"]);
    assert_eq!(
        result.updated_paths,
        [PathBuf::from("investigation-index.json")]
    );
    assert!(
        result
            .preserved_pending_paths
            .contains(&PathBuf::from("unselected"))
    );
    assert!(result.caller_owned_paths.is_empty());
    let actual: Value =
        serde_json::from_slice(&git(root, &["show", ":investigation-index.json"])).unwrap();
    assert_eq!(actual["entries"]["240229-alpha"]["title"], "work-a");
    assert_eq!(actual["entries"]["240229-beta"]["title"], "pending-b");
    assert_eq!(
        fs::read(root.join("investigation-index.json")).unwrap(),
        workspace
    );
    assert!(
        git(
            root,
            &["ls-files", "--stage", "-z", "--", "unselected", "alpha.md"]
        )
        .is_empty()
    );
}
