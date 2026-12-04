use super::*;

#[test]
fn managed_membership_from_nested_workspace_keeps_tracked_missing_and_excludes_ignored() {
    use record_cli::git::list_repository_workspace_files;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q"]);
    fs::create_dir_all(root.join("domain/owner")).unwrap();
    fs::create_dir_all(root.join("nested")).unwrap();
    fs::write(root.join("domain/owner/tracked.bin"), b"tracked").unwrap();
    git(root, &["add", "--", "domain/owner/tracked.bin"]);
    fs::write(root.join(".gitignore"), b"domain/owner/*.bin\n").unwrap();
    fs::write(root.join("domain/owner/ignored.bin"), b"ignore").unwrap();
    fs::write(root.join("domain/owner/live.txt"), b"include").unwrap();
    fs::remove_file(root.join("domain/owner/tracked.bin")).unwrap();
    let files =
        list_repository_workspace_files(&root.join("nested"), &[PathBuf::from("domain/owner")])
            .unwrap();
    assert_eq!(
        files,
        vec![
            PathBuf::from("domain/owner/live.txt"),
            PathBuf::from("domain/owner/tracked.bin")
        ]
    );
}
