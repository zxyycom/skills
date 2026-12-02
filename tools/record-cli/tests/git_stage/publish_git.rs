use super::*;

#[test]
fn publication_preserves_unselected_pending_and_worktree() {
    use record_cli::git::publish::{PendingFile, PendingUpdate, replace_selected};
    let dir = fixture_with_baseline(|root| {
        fs::write(root.join("deleted"), b"worktree sentinel\n").unwrap();
        fs::write(root.join("remove"), b"old selected").unwrap();
    });
    let root = dir.path();
    git(root, &["rm", "--cached", "--", "deleted"]);
    let oid = String::from_utf8(git(root, &["rev-parse", ":selected"])).unwrap();
    let oid = oid.trim();
    git(
        root,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            "100755",
            oid,
            "other-executable",
        ],
    );
    git(
        root,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            "120000",
            oid,
            "other-symlink",
        ],
    );
    let untouched_modes = git(
        root,
        &[
            "ls-files",
            "--stage",
            "--",
            "other-executable",
            "other-symlink",
        ],
    );
    git(root, &["update-index", "--skip-worktree", "unselected"]);
    let before_flags = git(root, &["ls-files", "-v", "--", "unselected"]);
    let before_other = git(root, &["show", ":unselected"]);
    let paths = ["selected", "remove", "executable", "link"].map(PathBuf::from);
    let snapshot = read_selected(root, &paths).unwrap();
    let updates = [
        ("selected", Some((0o100644, b"new pending\n".as_slice()))),
        ("remove", None),
        ("executable", Some((0o100755, b"new executable".as_slice()))),
        ("link", Some((0o120000, b"target/path".as_slice()))),
    ]
    .map(|(path, file)| PendingUpdate {
        path: path.into(),
        file: file.map(|(mode, bytes)| PendingFile {
            mode,
            bytes: bytes.to_vec(),
        }),
    });
    let changed = replace_selected(root, &snapshot, &updates).unwrap();
    assert_eq!(
        changed.changed_paths,
        ["executable", "link", "remove", "selected"].map(PathBuf::from)
    );
    let entries = String::from_utf8(git(
        root,
        &["ls-files", "--stage", "--", "executable", "link", "remove"],
    ))
    .unwrap();
    assert!(
        entries
            .lines()
            .any(|line| line.starts_with("100755 ") && line.ends_with("\texecutable"))
    );
    assert!(
        entries
            .lines()
            .any(|line| line.starts_with("120000 ") && line.ends_with("\tlink"))
    );
    assert_eq!(entries.lines().count(), 2);
    let fresh = read_selected(root, &paths).unwrap();
    let index_before_noop = fs::read(root.join(".git/index")).unwrap();
    assert!(
        replace_selected(root, &fresh, &updates)
            .unwrap()
            .changed_paths
            .is_empty()
    );
    assert_eq!(
        fs::read(root.join(".git/index")).unwrap(),
        index_before_noop
    );
    assert_pending_blobs(
        root,
        &[
            ("selected", b"new pending\n"),
            ("executable", b"new executable"),
            ("link", b"target/path"),
            ("unselected", &before_other),
        ],
    );
    assert_eq!(
        git(root, &["ls-files", "-v", "--", "unselected"]),
        before_flags
    );
    assert_eq!(fs::read(root.join("selected")).unwrap(), b"worktree\n");
    assert_eq!(
        fs::read(root.join("deleted")).unwrap(),
        b"worktree sentinel\n"
    );
    assert!(git(root, &["ls-files", "--", "deleted"]).is_empty());
    assert_eq!(
        git(
            root,
            &[
                "ls-files",
                "--stage",
                "--",
                "other-executable",
                "other-symlink"
            ]
        ),
        untouched_modes
    );
    assert!(!root.join(".git/index.lock").exists());
}
#[test]
fn busy_git_lock_reports_unknown_and_keeps_lock() {
    use record_cli::git::publish::{FailureKind, PendingFile, PendingUpdate, replace_selected};
    let dir = pending_fixture();
    let root = dir.path();
    let snapshot = read_selected(root, &[PathBuf::from("selected")]).unwrap();
    let updates = [PendingUpdate {
        path: PathBuf::from("selected"),
        file: Some(PendingFile {
            mode: 0o100644,
            bytes: b"new\n".to_vec(),
        }),
    }];
    fs::write(root.join(".git/index.lock"), b"other owner").unwrap();
    assert_eq!(
        replace_selected(root, &snapshot, &updates)
            .unwrap_err()
            .kind,
        FailureKind::PartialOrUnknown
    );
    assert_eq!(
        fs::read(root.join(".git/index.lock")).unwrap(),
        b"other owner"
    );
    assert_eq!(git(root, &["show", ":selected"]), b"pending\n");
}

#[test]
fn publication_preserves_conflict_until_predecessor_is_explicitly_deleted() {
    use record_cli::git::publish::{FailureKind, PendingFile, PendingUpdate, replace_selected};
    let file = || {
        Some(PendingFile {
            mode: 0o100644,
            bytes: b"replacement".to_vec(),
        })
    };
    let (existing, replacement) = ("clash/child", "clash");
    let dir = pending_fixture();
    let root = dir.path();
    let oid = String::from_utf8(git(root, &["rev-parse", ":unselected"])).unwrap();
    git(
        root,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("100644,{},{}", oid.trim(), existing),
        ],
    );
    let snapshot = read_selected(root, &[existing.into(), replacement.into()]).unwrap();
    let index_before = fs::read(root.join(".git/index")).unwrap();
    let error = replace_selected(
        root,
        &snapshot,
        &[PendingUpdate {
            path: replacement.into(),
            file: file(),
        }],
    )
    .unwrap_err();
    assert_eq!(error.kind, FailureKind::Failed);
    assert_eq!(fs::read(root.join(".git/index")).unwrap(), index_before);
    let updates = [
        PendingUpdate {
            path: existing.into(),
            file: None,
        },
        PendingUpdate {
            path: replacement.into(),
            file: file(),
        },
    ];
    let result = replace_selected(root, &snapshot, &updates).unwrap();
    assert_eq!(
        result.changed_paths,
        [replacement, existing].map(PathBuf::from)
    );
    assert_pending_blobs(
        root,
        &[
            (replacement, b"replacement"),
            ("unselected", b"other pending\n"),
        ],
    );
}

#[cfg(unix)]
#[test]
fn selected_executable_only_change_updates_mode_once() {
    use record_cli::{
        git::{
            core_file_mode,
            publish::{PendingFile, PendingUpdate, replace_selected},
            workspace_file_mode,
        },
        source::{ExpectedFile, RelativePath, capture, open_root},
    };
    use std::os::unix::fs::PermissionsExt;
    let dir = pending_fixture();
    let root = dir.path();
    git(root, &["config", "core.filemode", "true"]);
    fs::write(root.join("selected"), b"pending\n").unwrap();
    fs::set_permissions(root.join("selected"), fs::Permissions::from_mode(0o755)).unwrap();
    let before = String::from_utf8(git(root, &["ls-files", "--stage", "--", "selected"])).unwrap();
    let snapshot = read_selected(root, &[PathBuf::from("selected")]).unwrap();
    let handle = open_root(root).unwrap();
    let ExpectedFile::Present(source) =
        capture(&handle, &RelativePath::new("selected").unwrap()).unwrap()
    else {
        panic!("missing fixture")
    };
    assert!(core_file_mode(root).unwrap());
    let mode = workspace_file_mode(&handle, &source, snapshot.membership(), true).unwrap();
    assert_eq!(mode, 0o100755);
    let update = [PendingUpdate {
        path: PathBuf::from("selected"),
        file: Some(PendingFile {
            mode,
            bytes: source.bytes,
        }),
    }];
    assert_eq!(
        replace_selected(root, &snapshot, &update)
            .unwrap()
            .changed_paths,
        vec![PathBuf::from("selected")]
    );
    let after = String::from_utf8(git(root, &["ls-files", "--stage", "--", "selected"])).unwrap();
    assert!(before.starts_with("100644 "));
    assert!(after.starts_with("100755 "));
    assert_eq!(
        before.split_whitespace().nth(1),
        after.split_whitespace().nth(1)
    );
    let fresh = read_selected(root, &[PathBuf::from("selected")]).unwrap();
    assert!(
        replace_selected(root, &fresh, &update)
            .unwrap()
            .changed_paths
            .is_empty()
    );
}
