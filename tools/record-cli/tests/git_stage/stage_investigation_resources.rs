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
    let dir = fixture_with_baseline(|root| {
        fs::write(root.join("owner.md"), owner.as_bytes()).unwrap();
        fs::create_dir_all(root.join("_resources/240229-owner")).unwrap();
        fs::copy(
            raw_git_fixture("foreign-resource/_resources/240229-owner/file.txt"),
            root.join("_resources/240229-owner/file.txt"),
        )
        .unwrap();
        fs::copy(
            raw_git_fixture("foreign-resource/report.md"),
            root.join("report.md"),
        )
        .unwrap();
        fs::write(
            root.join("investigation-index.json"),
            index("Old title", old),
        )
        .unwrap();
    });
    let root = dir.path();
    git(root, &["config", "core.filemode", "false"]);
    git(root, &["rm", "--cached", "--", "owner.md"]);
    assert!(root.join("owner.md").exists());
    fs::write(
        root.join("_resources/240229-owner/file.txt"),
        b"worktree owner\n",
    )
    .unwrap();
    fs::write(root.join("report.md"), new.as_bytes()).unwrap();
    fs::write(
        root.join("investigation-index.json"),
        index("New title", &new),
    )
    .unwrap();
    let root_handle = open_root(root).unwrap();
    let index_path = RelativePath::new("investigation-index.json").unwrap();
    let before = fs::read(root.join(".git/index")).unwrap();
    assert!(matches!(
        stage_investigations(
            &root_handle,
            &index_path,
            &["240229-report".into()],
            StageScope::All
        ),
        Err(IndexStageError::Selection(reason)) if reason.contains("foreign resource differs from pending")
    ));
    assert_eq!(before, fs::read(root.join(".git/index")).unwrap());
    assert_eq!(fs::read(root.join("owner.md")).unwrap(), owner.as_bytes());
    assert!(git(root, &["ls-files", "--", "owner.md"]).is_empty());
}
#[test]
fn investigation_all_stages_deleted_owner_tree_when_directory_is_missing() {
    use record_cli::{
        source::{RelativePath, open_root},
        stage::{StageScope, investigation_scope::stage_investigations},
    };
    // Use the same LF bytes for the baseline, its fingerprint, and the edit.
    let old =
        include_str!("../fixtures/git-stage/deleted-resource/report.md").replace("\r\n", "\n");
    let new = old
        .strip_suffix("## 随附资源\n- [file](./_resources/240229-report/file.txt)\n")
        .unwrap();
    let index = |markdown, resources| {
        report_index(&[Report {
            id: "240229-report",
            path: "report.md",
            title: "Report title",
            markdown,
            resources,
        }])
    };
    let dir = fixture_with_baseline(|root| {
        fs::create_dir_all(root.join("_resources/240229-report")).unwrap();
        fs::copy(
            raw_git_fixture("deleted-resource/_resources/240229-report/file.txt"),
            root.join("_resources/240229-report/file.txt"),
        )
        .unwrap();
        fs::write(root.join("report.md"), &old).unwrap();
        fs::write(
            root.join("investigation-index.json"),
            index(&old, &["240229-report/file.txt"][..]),
        )
        .unwrap();
    });
    let root = dir.path();
    git(root, &["config", "core.filemode", "false"]);
    fs::remove_file(root.join("_resources/240229-report/file.txt")).unwrap();
    fs::remove_dir(root.join("_resources/240229-report")).unwrap();
    fs::remove_dir(root.join("_resources")).unwrap();
    fs::write(root.join("report.md"), new.as_bytes()).unwrap();
    fs::write(root.join("investigation-index.json"), index(new, &[])).unwrap();
    fs::write(
        root.join("240229-pending.md"),
        b"---\ntitle: \"Pending\"\nid: \"240229-pending\"\n---\n",
    )
    .unwrap();
    git(root, &["add", "--", "240229-pending.md"]);
    fs::remove_file(root.join("240229-pending.md")).unwrap();
    let result = stage_investigations(
        &open_root(root).unwrap(),
        &RelativePath::new("investigation-index.json").unwrap(),
        &["240229-report".into(), "pending".into()],
        StageScope::All,
    )
    .unwrap();
    assert_eq!(result.selected_ids, ["240229-report", "240229-pending"]);
    assert!(git(root, &["ls-files", "--", "240229-pending.md"]).is_empty());
    assert!(
        result
            .changed_paths
            .contains(&PathBuf::from("_resources/240229-report/file.txt"))
    );
    assert!(
        git(
            root,
            &[
                "ls-files",
                "--stage",
                "-z",
                "--",
                "_resources/240229-report/file.txt"
            ]
        )
        .is_empty()
    );
    assert_eq!(git(root, &["show", ":report.md"]), new.as_bytes());
    let index: serde_json::Value =
        serde_json::from_slice(&git(root, &["show", ":investigation-index.json"])).unwrap();
    assert_eq!(
        index["entries"]["240229-report"]["resourceIds"],
        serde_json::json!([])
    );
    assert_eq!(git(root, &["show", ":unselected"]), b"other pending\n");
}
