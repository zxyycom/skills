use super::*;

#[test]
fn disabled_filemode_keeps_pending_regular_mode_without_repository_access() {
    use crate::source::{RelativePath, SourceSnapshot, open_root};
    let dir = tempfile::tempdir().unwrap();
    let root = open_root(dir.path()).unwrap();
    let source = SourceSnapshot {
        path: RelativePath::new("source.md").unwrap(),
        bytes: b"current".to_vec(),
    };
    let mode = |mode| PendingSnapshot {
        entries: vec![PendingEntry {
            path: "source.md".into(),
            oid: "a".repeat(40),
            stage: 0,
            mode,
        }],
    };
    for expected in [0o100644, 0o100755] {
        assert_eq!(
            workspace_file_mode(&root, &source, &mode(expected), false).unwrap(),
            expected
        );
    }
    assert!(workspace_file_mode(&root, &source, &mode(0o120000), false).is_err());
}
