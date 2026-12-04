use super::*;

#[cfg(unix)]
#[test]
fn refreshed_namespace_and_selected_types_preserve_path_safety() {
    use std::os::unix::fs::symlink;
    let workspace = tempfile::tempdir().unwrap();
    let base = workspace.path().join("investigations/_resources/chosen");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("File.txt"), b"x").unwrap();
    let root = source::open_root(workspace.path()).unwrap();
    let mut context = ResourceContext::open(&root, "investigations", true).unwrap();
    let issues = context.direct_issues(&["chosen/file.txt".into()]).unwrap();
    assert!(
        issues
            .iter()
            .any(|issue| issue.contains("actual path casing"))
    );
    // A new exact spelling can coexist with the cached folded name on Unix.
    std::fs::write(base.join("file.txt"), b"different").unwrap();
    let directory = std::path::PathBuf::from("investigations/_resources/chosen");
    let relative = RelativePath::new(&directory).unwrap();
    context.directories.get_mut(&directory).unwrap().version =
        source::resource_directory_version(&root, &relative).unwrap();
    assert!(
        context
            .direct_issues(&["chosen/file.txt".into()])
            .unwrap()
            .is_empty()
    );
    std::fs::write(base.join("new.txt"), b"x").unwrap();
    assert!(
        context
            .direct_issues(&["chosen/new.txt".into()])
            .unwrap()
            .is_empty()
    );
    symlink("File.txt", base.join("link.txt")).unwrap();
    // Model a filesystem whose directory timestamp did not change: reuse the
    // pre-link listing with the current version rather than relying on timing.
    context.directories.get_mut(&directory).unwrap().version =
        source::resource_directory_version(&root, &relative).unwrap();
    let issues = context.direct_issues(&["chosen/link.txt".into()]).unwrap();
    assert!(issues.iter().any(|issue| issue.contains("symbolic link")));
    std::fs::create_dir(base.join("sub")).unwrap();
    symlink("sub", base.join("alias")).unwrap();
    let issues = context
        .direct_issues(&["chosen/alias/file.txt".into()])
        .unwrap();
    assert!(issues.iter().any(|issue| issue.contains("symbolic link")));
}
