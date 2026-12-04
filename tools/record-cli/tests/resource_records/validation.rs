use super::*;

#[test]
fn three_frame_pack_preserves_order_and_exact_versions() {
    let d = fixture();
    let p = d.path();
    for (id, version) in [("residual", "v05"), ("charge", "v04"), ("breath", "v07")] {
        write(
            p,
            id,
            &format!(
                "---\nschemaVersion: 1\nkind: resource\nid: {id}\ntitle: 状态\ncollection: root\nversions:\n  - id: {version}\n    files:\n      - id: frame\n        role: primary\n        sha256: null\n        locations: []\n        gap: 未保管\n    members: []\n---\n"
            ),
        );
    }
    write(
        p,
        "states",
        r#"---
schemaVersion: 1
kind: resource
id: states
title: 三态
collection: root
versions:
  - id: v3
    files:
      - id: preview
        role: derivative
        sha256: null
        locations: []
        gap: 未保管
    members:
      - {id: residual, target: {resource: residual, version: v05, member: frame}, role: first}
      - {id: charge, target: {resource: charge, version: v04, member: frame}, role: second}
      - {id: breath, target: {resource: breath, version: v07, member: frame}, role: third}
---
"#,
    );
    successful_result(p, &["maintenance", "rebuild-index", "--apply"]);
    let show = successful_result(p, &["show", "states@v3"]);
    let members = show["selected"]["version"]["members"].as_array().unwrap();
    let targets: Vec<_> = members
        .iter()
        .map(|m| {
            (
                m["id"].as_str().unwrap(),
                m["target"]["resource"].as_str().unwrap(),
                m["target"]["version"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        targets,
        [
            ("residual", "residual", "v05"),
            ("charge", "charge", "v04"),
            ("breath", "breath", "v07"),
        ]
    );
}
#[cfg(windows)]
#[test]
fn replace_failure_preserves_previous_index() {
    let d = fixture();
    let p = d.path();
    assert!(
        run(p, &["maintenance", "rebuild-index", "--apply"])
            .0
            .status
            .success()
    );
    let index = p.join("resources/resource-index.json");
    let before = fs::read(&index).unwrap();
    let source = p.join("resources/records/base.md");
    let t = fs::read_to_string(&source).unwrap();
    fs::write(source, t.replace("底图正文", "更新正文")).unwrap();
    let original_permissions = fs::metadata(&index).unwrap().permissions();
    let mut read_only = original_permissions.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&index, read_only).unwrap();
    let (output, result) = run(p, &["maintenance", "rebuild-index", "--apply"]);
    fs::set_permissions(&index, original_permissions).unwrap();
    assert_eq!(output.status.code(), Some(1), "{result}");
    assert_eq!(before, fs::read(index).unwrap());
}
