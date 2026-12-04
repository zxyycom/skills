use super::parse_frontmatter;
const SAMPLE: &str = "---\ntitle: Decision title\nid: 240229-record\nstatus: candidate\nalignment: null\ncreatedAt: null\npurpose: Purpose text\nbackground: Background text\ndecision: Decision text\ntags: [tag]\nrelations: []\n---\n\n## 目的\n";

#[test]
fn established_document_projects_only_when_body_and_path_are_valid() {
    let source = SAMPLE
        .replace("status: candidate", "status: active")
        .replace("alignment: null", "alignment: aligned")
        .replace("createdAt: null", "createdAt: 2024-02-29T00:00:00Z")
        .replace(
            "## 目的\n",
            "## 目的\n目的\n## 背景\n背景\n## 决策\n- 采用: 选择\n",
        );
    let parsed = super::parse_established(source.as_bytes(), "240229-record", "record.md").unwrap();
    assert_eq!(parsed.state.name, "record");
    assert!(
        super::parse_established(source.as_bytes(), "240229-record", "archive/record.md").is_err()
    );
}
#[test]
fn candidate_body_keeps_scaffold_and_readiness_separate() {
    let scaffold = "## 目的\n\n## 背景\n\n## 决策\n";
    let result = super::assess_body(scaffold, true);
    assert!(result.scaffold_errors.is_empty());
    assert!(!result.body_ready);
    let ready = "## 目的\n目的\n## 背景\n背景\n## 决策\n- 采用：选择\n";
    let result = super::assess_body(ready, true);
    assert!(result.scaffold_errors.is_empty());
    assert!(result.body_ready);
    assert!(
        !super::assess_body("## 背景\n内容\n", true)
            .scaffold_errors
            .is_empty()
    );
}

#[test]
fn decision_adopted_value_requires_supported_marker_and_same_line_content() {
    let body = |line: &str| format!("## 目的\n目的\n## 背景\n背景\n## 决策\n{line}\n");
    let ready = super::assess_body(&body("- 采用: 选择"), false);
    assert!(ready.body_ready && ready.scaffold_errors.is_empty());
    let missing = super::assess_body(&body("- 采用:\n选择"), false);
    assert!(!missing.body_ready && missing.scaffold_errors.iter().any(|e| e.contains("采用")));
}
#[test]
fn established_decision_requires_explicit_alignment_for_active_and_archived() {
    for status in ["active", "archived"] {
        let valid = SAMPLE
            .replace("status: candidate", &format!("status: {status}"))
            .replace("alignment: null", "alignment: aligned")
            .replace("createdAt: null", "createdAt: 2024-02-29T00:00:00Z");
        assert!(parse_frontmatter(valid.as_bytes(), "240229-record").is_ok());
        let invalid = valid.replace("alignment: aligned", "alignment: null");
        assert!(parse_frontmatter(invalid.as_bytes(), "240229-record").is_err());
    }
}
