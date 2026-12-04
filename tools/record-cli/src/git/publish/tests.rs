use super::*;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

fn git(root: &Path, args: &[&str], input: Option<&[u8]>) -> Vec<u8> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(bytes) = input {
        child.stdin.take().unwrap().write_all(bytes).unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn fixture() -> tempfile::TempDir {
    super::super::command::check_git_context().unwrap();
    let dir = tempfile::tempdir().unwrap();
    git(
        dir.path(),
        &["init", "-q", "--object-format=sha1", "--template="],
        None,
    );
    fs::write(dir.path().join("keep"), b"unselected pending").unwrap();
    git(dir.path(), &["add", "--", "keep"], None);
    dir
}

fn updates(count: usize) -> Vec<PendingUpdate> {
    (0..count)
        .map(|i| PendingUpdate {
            path: PathBuf::from(format!("selected-{i:03}")),
            file: Some(PendingFile {
                mode: if i == 0 { 0o100755 } else { 0o100644 },
                bytes: format!("content-{}", i % 10).into_bytes(),
            }),
        })
        .collect()
}

#[test]
fn concurrent_preparation_preserves_pending_and_deduplicates_content() {
    // Ten unique blobs cross the parallel preparation threshold; one has two paths.
    let count = 11;
    let dir = fixture();
    let root = dir.path();
    let updates = updates(count);
    let paths = updates
        .iter()
        .map(|update| update.path.clone())
        .collect::<Vec<_>>();
    let snapshot = super::super::read_selected(root, &paths).unwrap();
    let prior_keep = snapshot
        .membership()
        .entries
        .iter()
        .find(|entry| entry.path == Path::new("keep"))
        .unwrap()
        .clone();
    let result = replace_selected(root, &snapshot, &updates).unwrap();
    assert_eq!(result.changed_paths.len(), count);
    let selected = super::super::read_selected(root, &paths).unwrap();
    let entries = &selected.membership().entries;
    assert_eq!(
        entries.iter().find(|entry| entry.path == Path::new("keep")),
        Some(&prior_keep)
    );
    for update in &updates {
        let expected = update.file.as_ref().unwrap();
        let blob = selected
            .blobs()
            .iter()
            .find(|(path, _)| path == &update.path)
            .unwrap();
        assert_eq!(blob.1, expected.bytes, "{:?}", update.path);
        let entry = entries
            .iter()
            .find(|entry| entry.path == update.path)
            .unwrap();
        assert_eq!(entry.mode, expected.mode, "{:?}", update.path);
    }
    assert_eq!(
        entries.iter().find(|e| e.path == paths[0]).unwrap().oid,
        entries.iter().find(|e| e.path == paths[10]).unwrap().oid
    );
}

#[test]
fn object_write_failure_does_not_change_index() {
    let dir = fixture();
    let root = dir.path();
    let updates = updates(20);
    let paths = updates
        .iter()
        .map(|update| update.path.clone())
        .collect::<Vec<_>>();
    let snapshot = super::super::read_selected(root, &paths).unwrap();
    let index = root.join(".git/index");
    let before = fs::read(&index).unwrap();
    let bytes = &updates[0].file.as_ref().unwrap().bytes;
    let oid = String::from_utf8(git(root, &["hash-object", "--stdin"], Some(bytes))).unwrap();
    let dir = root.join(".git/objects").join(&oid[..2]);
    assert!(!dir.exists());
    fs::write(&dir, b"block object directory").unwrap();
    let error = replace_selected(root, &snapshot, &updates).unwrap_err();
    assert_eq!(error.kind, FailureKind::Failed);
    assert_eq!(fs::read(index).unwrap(), before);
}

#[test]
fn path_conflicts_are_component_based_and_allow_only_explicit_removal() {
    for (existing, target) in [("a", "a/child"), ("a/child", "a")] {
        let existing = PathBuf::from(existing);
        let target = PathBuf::from(target);
        let membership = super::super::PendingSnapshot {
            entries: vec![super::super::PendingEntry {
                path: existing.clone(),
                mode: 0o100644,
                oid: "a".repeat(40),
                stage: 0,
            }],
        };
        let file = Some(PendingFile {
            mode: 0o100644,
            bytes: b"new".to_vec(),
        });
        let only_target = Targets::from([(target.clone(), &file)]);
        assert!(check_conflicts(&membership, &only_target).is_err());
        let with_delete = Targets::from([(existing.clone(), &None), (target.clone(), &file)]);
        assert!(check_conflicts(&membership, &with_delete).is_ok());
        let competing = Targets::from([(existing, &file), (target, &file)]);
        let empty = super::super::PendingSnapshot { entries: vec![] };
        assert!(check_conflicts(&empty, &competing).is_err());
        let similar = Targets::from([(PathBuf::from("ab/child"), &file)]);
        assert!(check_conflicts(&membership, &similar).is_ok());
    }
}
