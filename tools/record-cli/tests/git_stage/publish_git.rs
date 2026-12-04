use super::*;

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
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q"]);
    fs::create_dir(root.join(replacement)).unwrap();
    fs::write(root.join(existing), b"original pending\n").unwrap();
    fs::write(root.join("unselected"), b"other pending\n").unwrap();
    git(root, &["add", "--", existing, "unselected"]);
    fs::write(root.join(existing), b"worktree\n").unwrap();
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
    assert_eq!(fs::read(root.join(existing)).unwrap(), b"worktree\n");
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
