use super::*;

#[test]
fn investigation_domain_stages_managed_owner_tree_and_ignores_extras() {
    use record_cli::{
        source::{RelativePath, open_root},
        stage::{StageScope, investigation_scope::stage_investigations},
    };
    let old = include_str!("../../fixtures/git-stage/resources/report.md");
    let new = old.replace("Old title", "New title");
    let index = |title, markdown| {
        report_index(&[Report {
            id: "240229-report",
            path: "report.md",
            title,
            markdown,
            resources: &["240229-report/file.txt"],
        }])
    };
    let old_index = index("Old title", old);
    let dir = fixture_with_baseline(|root| {
        let tree = root.join("_resources/240229-report");
        fs::create_dir_all(&tree).unwrap();
        let raw = raw_git_fixture("resources/_resources/240229-report");
        for name in ["file.txt", "remove.txt", "revive.txt"] {
            fs::copy(raw.join(name), tree.join(name)).unwrap();
        }
        fs::copy(
            raw_git_fixture("resources/report.md"),
            root.join("report.md"),
        )
        .unwrap();
        fs::write(root.join("investigation-index.json"), &old_index).unwrap();
    });
    let root = dir.path();
    git(root, &["config", "core.filemode", "false"]);
    git(root, &["rm", "--cached", "--", "investigation-index.json"]);
    let revived_bytes = fs::read(root.join("_resources/240229-report/revive.txt")).unwrap();
    fs::create_dir_all(root.join("_resources/240229-other")).unwrap();
    fs::write(
        root.join("_resources/240229-other/unreadable.txt"),
        b"private unrelated object\n",
    )
    .unwrap();
    let pending_extra = root.join("_resources/240229-report/pending only.txt");
    fs::write(&pending_extra, b"pending-only member").unwrap();
    git(
        root,
        &[
            "add",
            "--",
            "_resources/240229-other/unreadable.txt",
            "_resources/240229-report/pending only.txt",
        ],
    );
    fs::remove_file(&pending_extra).unwrap();
    let unrelated_oid = String::from_utf8(git(
        root,
        &["rev-parse", ":_resources/240229-other/unreadable.txt"],
    ))
    .unwrap();
    let oid = unrelated_oid.trim();
    fs::remove_file(root.join(".git/objects").join(&oid[..2]).join(&oid[2..])).unwrap();
    git(
        root,
        &[
            "rm",
            "--cached",
            "-q",
            "--",
            "_resources/240229-report/revive.txt",
        ],
    );
    git(
        root,
        &[
            "update-index",
            "--chmod=+x",
            "_resources/240229-report/file.txt",
        ],
    );
    fs::write(
        root.join("_resources/240229-report/file.txt"),
        b"new file\n",
    )
    .unwrap();
    fs::remove_file(root.join("_resources/240229-report/remove.txt")).unwrap();
    fs::write(
        root.join("_resources/240229-report/new-extra.txt"),
        b"new extra\n",
    )
    .unwrap();
    fs::write(
        root.join("_resources/240229-report/new extra.txt"),
        b"space name\n",
    )
    .unwrap();
    fs::write(
        root.join(".gitignore"),
        b"_resources/240229-report/ignored.txt\n_resources/240229-report/revive.txt\n",
    )
    .unwrap();
    fs::write(
        root.join("_resources/240229-report/ignored.txt"),
        b"ignored sentinel\n",
    )
    .unwrap();
    fs::write(root.join("report.md"), new.as_bytes()).unwrap();
    let workspace_index = index("New title", &new);
    fs::write(root.join("investigation-index.json"), &workspace_index).unwrap();
    let result = stage_investigations(
        &open_root(root).unwrap(),
        &RelativePath::new("investigation-index.json").unwrap(),
        &["240229-report".into()],
        StageScope::Domain,
    )
    .unwrap();
    for path in [
        "_resources/240229-report/revive.txt",
        "report.md",
        "_resources/240229-report/file.txt",
        "_resources/240229-report/new-extra.txt",
        "_resources/240229-report/remove.txt",
    ] {
        assert!(
            result.updated_paths.contains(&PathBuf::from(path)),
            "{path}"
        );
    }
    assert_pending_blobs(
        root,
        &[
            ("report.md", new.as_bytes()),
            ("_resources/240229-report/revive.txt", &revived_bytes),
            ("_resources/240229-report/file.txt", b"new file\n"),
            ("_resources/240229-report/new-extra.txt", b"new extra\n"),
            ("_resources/240229-report/new extra.txt", b"space name\n"),
            ("unselected", b"other pending\n"),
        ],
    );
    let modes = String::from_utf8(git(
        root,
        &[
            "ls-files",
            "--stage",
            "--",
            "_resources/240229-report/file.txt",
        ],
    ))
    .unwrap();
    assert!(modes.starts_with("100755 "));
    assert!(
        git(
            root,
            &[
                "ls-files",
                "--stage",
                "-z",
                "--",
                "_resources/240229-report/remove.txt",
                "_resources/240229-report/ignored.txt",
                "_resources/240229-report/pending only.txt",
                "investigation-index.json",
            ]
        )
        .is_empty()
    );
    assert_eq!(
        fs::read(root.join("investigation-index.json")).unwrap(),
        workspace_index
    );
    assert_eq!(
        fs::read(root.join("_resources/240229-report/ignored.txt")).unwrap(),
        b"ignored sentinel\n"
    );
    assert_eq!(
        String::from_utf8(git(
            root,
            &["rev-parse", ":_resources/240229-other/unreadable.txt"]
        ))
        .unwrap(),
        unrelated_oid
    );
}
