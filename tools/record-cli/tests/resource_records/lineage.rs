use super::*;

#[test]
fn ordered_inputs_alias_terminals_and_downstream() {
    let d = fixture();
    let p = d.path();
    write(
        p,
        "output",
        r#"---
schemaVersion: 1
kind: resource
id: output
title: 换鳞
collection: root
versions:
  - id: v1
    files:
      - id: result
        role: primary
        sha256: null
        locations: []
        gap: 历史输出未保管
        relations:
          - type: input
            target: {record: {resource: base, version: v1, member: original}}
            evidence: {path: calls.md, locator: run-1}
            scope: 编辑底图
            order: 1
          - type: input
            target: {record: {resource: pack, version: v1, member: frame}}
            evidence: {path: calls.md, locator: run-1}
            scope: 裁片参考
            order: 2
          - type: reference
            target: {unknown: 未登记人工对照}
            evidence: {path: calls.md, locator: review}
            scope: 比较
    members: []
---
正文
"#,
    );
    assert!(
        run(p, &["maintenance", "rebuild-index", "--apply"])
            .0
            .status
            .success()
    );
    let trace = successful_result(
        p,
        &[
            "trace",
            "output@v1/result",
            "--type",
            "input",
            "--type",
            "reference",
        ],
    );
    let edges = trace["edges"].as_array().unwrap();
    let inputs: Vec<_> = edges
        .iter()
        .filter(|edge| edge["type"] == "input")
        .collect();
    assert_eq!(inputs.len(), 2, "{trace}");
    assert_eq!(inputs[0]["evidence"]["order"], 1);
    assert_eq!(inputs[0]["to"], "base@v1/original");
    assert_eq!(inputs[1]["evidence"]["order"], 2);
    assert_eq!(
        inputs[1]["evidence"]["target"]["record"]["resource"],
        "pack"
    );
    assert_eq!(inputs[1]["to"], "base@v1/crop");
    assert_eq!(trace["unexpandedTerminals"], 1);
    let terminal = edges
        .iter()
        .find(|edge| edge["type"] == "reference")
        .unwrap();
    assert_eq!(terminal["terminal"]["unknown"], "未登记人工对照");
}
