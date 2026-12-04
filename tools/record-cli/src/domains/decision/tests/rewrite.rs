use super::parse_frontmatter;
const SAMPLE: &str = "---\ntitle: Decision title\nid: 240229-record\nstatus: candidate\nalignment: null\ncreatedAt: null\npurpose: Purpose text\nbackground: Background text\ndecision: Decision text\ntags: [tag]\nrelations: []\n---\n\n## 目的\n";

#[test]
fn local_rewrite_preserves_bom_crlf_comments_anchors_and_unselected_multiline() {
    let input = "\u{feff}---\r\ntitle: 'Decision title' # title comment\r\nid: 240229-record\r\nstatus: candidate # status comment\r\nalignment: null # alignment comment\r\ncreatedAt: null # timestamp comment\r\npurpose: &p >-\r\n  Purpose text\r\nbackground: *p\r\ndecision: Decision text\r\ntags: &tags [tag] # anchor stays\r\nrelations: [] # relation comment\r\n---\r\n\r\n## 目的\r\n正文\r\n";
    let output = super::replace_metadata(
        input.as_bytes(),
        "240229-record",
        super::MetadataUpdate {
            status: "active",
            alignment: Some("aligned"),
            created_at: Some("2024-02-29T00:00:00Z"),
            relations: None,
        },
    )
    .unwrap();
    let expected = input
        .replace("status: candidate", "status: active")
        .replace("alignment: null", "alignment: aligned")
        .replace("createdAt: null", "createdAt: 2024-02-29T00:00:00Z");
    assert_eq!(output, expected);
}
#[test]
fn flow_mapping_publish_preserves_unselected_bytes_bom_and_crlf() {
    let input = "\u{feff}---\r\n{title: Example title, id: 261106-one, status: candidate, alignment: null, createdAt: null, purpose: Some purpose, background: Some background, decision: Some decision, tags: [test], relations: []}\r\n---\r\n\r\n## 目的\r\n目的\r\n## 背景\r\n背景\r\n## 决策\r\n- 采用: 方案\r\n";
    let output = super::replace_metadata(
        input.as_bytes(),
        "261106-one",
        super::MetadataUpdate {
            status: "active",
            alignment: Some("unaligned"),
            created_at: Some("2026-11-06T12:00:00Z"),
            relations: None,
        },
    )
    .unwrap();
    let expected = input
        .replace("status: candidate", "status: active")
        .replace("alignment: null", "alignment: unaligned")
        .replace("createdAt: null", "createdAt: 2026-11-06T12:00:00Z");
    assert_eq!(output, expected);
}
#[test]
fn flow_relations_and_identity_handle_nested_commas_and_unicode() {
    let input = "---\n{title: \"测试, title\", id: 261106-one, status: active, alignment: aligned, createdAt: 2026-11-06T12:00:00Z, purpose: Some purpose, background: Some background, decision: Some decision, tags: [test], relations: [{type: 修订, target: old, summary: \"reason, yes\"}]}\n---\n\n## 目的\n";
    let output = super::replace_identity(input.as_bytes(), "261106-one", "old", "new").unwrap();
    let parsed = parse_frontmatter(output.as_bytes(), "261106-one").unwrap();
    assert_eq!(parsed.relations[0].target, "new");
    assert!(output.contains("title: \"测试, title\""));
    assert_eq!(parsed.relations[0].summary.as_deref(), Some("reason, yes"));
    assert!(output.ends_with("---\n\n## 目的\n"));
}
#[test]
fn changing_an_anchor_used_by_other_fields_fails_closed() {
    let input = SAMPLE
        .replace("status: candidate", "status: &shared candidate")
        .replace("background: Background text", "background: *shared");
    assert!(super::parse_frontmatter(input.as_bytes(), "240229-record").is_ok());
    assert!(
        super::replace_metadata(
            input.as_bytes(),
            "240229-record",
            super::MetadataUpdate {
                status: "active",
                alignment: Some("aligned"),
                created_at: Some("2024-02-29T00:00:00Z"),
                relations: None
            }
        )
        .is_err()
    );
}
