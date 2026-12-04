use super::*;
use serde_json::json;

const GUIDE: &str = "[{kind: document, path: missing/guide}]";

fn logical(entries: &str) -> String {
    format!(
        "---\nschemaVersion: 1\nkind: resource\nid: logical\ntitle: 实验批次\ncollection: root\nversions:\n  - id: v1\n    files: []\n    members: []\n    entries: {entries}\n---\n实验说明\n"
    )
}

fn logical_fixture(entries: &str) -> tempfile::TempDir {
    let d = empty_fixture();
    write(
        d.path(),
        "root",
        "---\nschemaVersion: 1\nkind: collection\nid: root\ntitle: 根\n---\n",
    );
    write(d.path(), "logical", &logical(entries));
    d
}

#[test]
fn logical_entries_round_trip_alongside_exact_versions() {
    let d = fixture();
    let p = d.path();
    write(
        p,
        "logical",
        &logical(
            "[{kind: directory, path: missing/assets}, {kind: document, path: missing/readme.md}]",
        ),
    );

    // Both entry paths start absent; the old file, pack and selection are valid in the same index.
    assert_eq!(
        successful_result(p, &["maintenance", "rebuild-index", "--apply"])["changed"],
        true
    );
    let show = successful_result(p, &["show", "logical@v1"]);
    assert_eq!(
        show["selected"]["version"]["entries"],
        json!([
            {"kind": "directory", "path": "missing/assets"},
            {"kind": "document", "path": "missing/readme.md"}
        ])
    );

    fs::create_dir_all(p.join("missing/assets")).unwrap();
    fs::write(p.join("missing/assets/process.txt"), "process note").unwrap();
    fs::write(p.join("missing/readme.md"), "updated description").unwrap();
    assert_eq!(
        successful_result(p, &["maintenance", "rebuild-index", "--apply"])["changed"],
        false
    );
}

#[test]
fn every_logical_entry_requires_a_safe_relative_path() {
    let d = logical_fixture("[{kind: directory, path: assets}, {kind: document, path: ../secret}]");
    assert_error(
        d.path(),
        &["maintenance", "rebuild-index", "--apply"],
        1,
        &["logical.md", "entries[1].path", "relative path"],
    );
}

#[test]
fn selection_can_target_a_logical_version_but_not_an_entry() {
    let d = logical_fixture(GUIDE);
    let p = d.path();
    let root = r#"---
schemaVersion: 1
kind: collection
id: root
title: 根
selections:
  - slot: reference
    target: {resource: logical, version: v1}
    basis: agent-provisional
    scope: 实验入口
    evidence: {path: note.md}
---
"#;
    write(p, "root", root);
    successful_result(p, &["maintenance", "rebuild-index", "--apply"]);
    let show = successful_result(p, &["show", "root"]);
    assert_eq!(
        show["record"]["selections"][0]["target"],
        json!({"resource": "logical", "version": "v1"})
    );

    write(
        p,
        "root",
        &root.replace(
            "resource: logical, version: v1",
            "resource: logical, version: v1, member: guide",
        ),
    );
    assert_error(
        p,
        &["maintenance", "rebuild-index", "--apply"],
        1,
        &["root.md", "selections.reference", "target missing"],
    );
}
