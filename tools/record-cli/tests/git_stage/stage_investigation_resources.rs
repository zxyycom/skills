use super::*;
use stage_investigation_fixture::{Report, report_index};

#[test]
fn investigation_all_rejects_foreign_resource_with_pending_drift() {
    use record_cli::{
        source::{RelativePath, open_root},
        stage::{
            StageScope, index_scope::IndexStageError, investigation_scope::stage_investigations,
        },
    };
    let resource = "_resources/240229-owner/file.txt";
    let old = include_str!("../fixtures/git-stage/foreign-resource/report.md");
    let new = old.replace("Old title", "New title");
    let owner = old
        .replace("Old title", "Owner title")
        .replace("240229-report", "240229-owner");
    let index = |title, markdown| {
        let resources = &["240229-owner/file.txt"];
        report_index(&[
            Report {
                id: "240229-owner",
                path: "owner.md",
                title: "Owner title",
                markdown: &owner,
                resources,
            },
            Report {
                id: "240229-report",
                path: "report.md",
                title,
                markdown,
                resources,
            },
        ])
    };
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("owner.md"), &owner).unwrap();
    fs::write(root.join("report.md"), old).unwrap();
    fs::create_dir_all(root.join("_resources/240229-owner")).unwrap();
    fs::write(
        root.join(resource),
        include_bytes!("../fixtures/git-stage/foreign-resource/_resources/240229-owner/file.txt"),
    )
    .unwrap();
    fs::write(
        root.join("investigation-index.json"),
        index("Old title", old),
    )
    .unwrap();
    commit_fixture(root);
    fs::write(root.join(resource), b"worktree owner\n").unwrap();
    fs::write(root.join("report.md"), &new).unwrap();
    fs::write(
        root.join("investigation-index.json"),
        index("New title", &new),
    )
    .unwrap();
    let handle = open_root(root).unwrap();
    let index_path = RelativePath::new("investigation-index.json").unwrap();
    let before = fs::read(root.join(".git/index")).unwrap();
    assert!(matches!(
        stage_investigations(&handle, &index_path, &["240229-report".into()], StageScope::All),
        Err(IndexStageError::Selection(reason)) if reason.contains("foreign resource differs from pending")
    ));
    assert_eq!(fs::read(root.join(".git/index")).unwrap(), before);
    assert_eq!(fs::read(root.join(resource)).unwrap(), b"worktree owner\n");
}
