use super::*;

#[test]
fn investigation_domain_stages_mixed_source_paths_and_preserves_unselected_pending() {
    use record_cli::{
        source::{RelativePath, open_root},
        stage::{StageScope, investigation_scope::stage_investigations},
    };
    let added = source_doc("240229-alpha", "Added");
    let moved = source_doc("240229-bravo", "Moved");
    let deleted = source_doc("240229-charlie", "Deleted");
    let left = source_doc("240229-delta", "Left");
    let right = source_doc("240229-echo", "Right");
    let untouched = source_doc("240229-foxtrot", "Untouched");
    let replaced = source_doc("240229-golf", "Replaced");
    let replacement = source_doc("240229-hotel", "Replacement");
    let old = [
        ("240229-bravo", "old.md", "Moved", moved.as_str()),
        ("240229-charlie", "delete.md", "Deleted", deleted.as_str()),
        ("240229-delta", "left.md", "Left", left.as_str()),
        ("240229-echo", "right.md", "Right", right.as_str()),
        ("240229-golf", "reused.md", "Replaced", replaced.as_str()),
        (
            "240229-foxtrot",
            "240229-alpha.md",
            "Untouched",
            untouched.as_str(),
        ),
    ];
    let current = [
        ("240229-alpha", "add.md", "Added", added.as_str()),
        ("240229-bravo", "move.md", "Moved", moved.as_str()),
        ("240229-delta", "right.md", "Left", left.as_str()),
        ("240229-echo", "left.md", "Right", right.as_str()),
        (
            "240229-hotel",
            "reused.md",
            "Replacement",
            replacement.as_str(),
        ),
    ];
    let index = "investigation-index.json";
    let head_index = source_index(&old);
    let dir = fixture_with_baseline(|root| {
        for (_, path, _, body) in &old {
            fs::write(root.join(path), body).unwrap();
        }
        fs::write(root.join(index), &head_index).unwrap();
        fs::create_dir_all(root.join("_resources/240229-charlie")).unwrap();
        fs::write(root.join("_resources/240229-charlie/old.txt"), b"old").unwrap();
    });
    let root = dir.path();
    let head = git(root, &["rev-parse", "HEAD"]);
    let pending = source_doc("240229-foxtrot", "Pending");
    fs::write(root.join("240229-alpha.md"), &pending).unwrap();
    let removed_from_pending = source_doc("240229-pending", "Pending only");
    let mut pending_sources = old;
    pending_sources[0].1 = "staged-old.md";
    let pending_index = source_index(
        &[
            pending_sources.as_slice(),
            &[(
                "240229-pending",
                "only-pending.md",
                "Pending only",
                &removed_from_pending,
            )],
        ]
        .concat(),
    );
    fs::write(root.join(index), &pending_index).unwrap();
    fs::rename(root.join("old.md"), root.join("staged-old.md")).unwrap();
    fs::write(root.join("only-pending.md"), &removed_from_pending).unwrap();
    fs::write(root.join("unclaimed.md"), &moved).unwrap();
    git(root, &["add", "--all"]);
    fs::remove_file(root.join("only-pending.md")).unwrap();
    fs::remove_file(root.join("staged-old.md")).unwrap();
    fs::write(root.join("unclaimed-worktree.md"), &deleted).unwrap();
    fs::write(root.join("240229-alpha.md"), &untouched).unwrap();
    for (_, path, _, body) in &current {
        fs::write(root.join(path), body).unwrap();
    }
    let deleted_paths = ["old.md", "delete.md", "_resources/240229-charlie/old.txt"];
    let unstaged_paths = ["staged-old.md", "only-pending.md", "unclaimed-worktree.md"];
    for path in &deleted_paths[1..] {
        fs::remove_file(root.join(path)).unwrap();
    }
    fs::create_dir_all(root.join("_resources/240229-alpha")).unwrap();
    fs::write(root.join("_resources/240229-alpha/new.txt"), b"new").unwrap();
    let workspace = source_index(&[current.as_slice(), &old[5..]].concat());
    fs::write(root.join(index), &workspace).unwrap();

    let selected = [
        "alpha", "bravo", "charlie", "delta", "echo", "golf", "hotel", "pending",
    ]
    .map(|name| format!("240229-{name}"));
    let result = stage_investigations(
        &open_root(root).unwrap(),
        &RelativePath::new(index).unwrap(),
        &selected,
        StageScope::Domain,
    )
    .unwrap();

    assert_eq!(result.selected_ids, selected);
    for (_, path, _, body) in &current {
        assert_eq!(fs::read(root.join(path)).unwrap(), body.as_bytes());
    }
    let paths = [
        ["ls-files", "--stage", "--"].as_slice(),
        &deleted_paths,
        &unstaged_paths,
    ]
    .concat();
    assert!(git(root, &paths).is_empty());
    let mut expected: Vec<_> = current
        .iter()
        .map(|(_, path, _, body)| (*path, body.as_bytes()))
        .collect();
    expected.extend([
        ("_resources/240229-alpha/new.txt", b"new".as_slice()),
        ("240229-alpha.md", pending.as_bytes()),
        ("unselected", b"other pending\n"),
        ("unclaimed.md", moved.as_bytes()),
        (index, &pending_index),
    ]);
    assert_pending_blobs(root, &expected);
    assert_eq!(
        fs::read(root.join("unclaimed-worktree.md")).unwrap(),
        deleted.as_bytes()
    );
    assert_eq!(fs::read(root.join(index)).unwrap(), workspace);
    assert_eq!(git(root, &["rev-parse", "HEAD"]), head);
}
