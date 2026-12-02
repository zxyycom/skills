#[cfg(unix)]
use super::*;

#[cfg(unix)]
#[test]
fn investigation_stage_checks_selected_symlink_but_not_unselected_owner_tree() {
    use record_cli::{
        source::{RelativePath, open_root},
        stage::{StageScope, investigation_scope::stage_investigations},
    };
    use std::os::unix::fs::symlink;

    let old = source_doc("240229-alpha", "Old");
    let current = source_doc("240229-alpha", "Current");
    let index = "investigation-index.json";
    let dir = fixture_with_baseline(|root| {
        fs::write(root.join("report.md"), &old).unwrap();
        fs::write(
            root.join(index),
            source_index(&[("240229-alpha", "report.md", "Old", &old)]),
        )
        .unwrap();
    });
    let root = dir.path();
    fs::write(root.join("report.md"), &current).unwrap();
    fs::write(
        root.join(index),
        source_index(&[("240229-alpha", "report.md", "Current", &current)]),
    )
    .unwrap();

    let external = tempfile::tempdir().unwrap();
    let outside = external.path().join("outside.txt");
    fs::write(&outside, b"outside remains").unwrap();
    let owner = root.join("_resources/240229-alpha");
    fs::create_dir_all(&owner).unwrap();
    let selected = owner.join("unreferenced.txt");
    let unrelated = root.join("_resources/240229-other");
    symlink(&outside, &selected).unwrap();
    symlink(external.path(), &unrelated).unwrap();
    let handle = open_root(root).unwrap();
    let path = RelativePath::new(index).unwrap();
    let stage =
        || stage_investigations(&handle, &path, &["240229-alpha".into()], StageScope::Domain);

    let before = fs::read(root.join(".git/index")).unwrap();
    assert!(stage().is_err());
    assert_eq!(fs::read(root.join(".git/index")).unwrap(), before);
    assert!(fs::symlink_metadata(&selected).unwrap().is_symlink());

    fs::remove_file(selected).unwrap();
    stage().unwrap();
    assert_eq!(git(root, &["show", ":report.md"]), current.as_bytes());
    assert!(git(root, &["ls-files", "--", "_resources/240229-other"]).is_empty());
    assert!(fs::symlink_metadata(unrelated).unwrap().is_symlink());
    assert_eq!(fs::read(outside).unwrap(), b"outside remains");
}
