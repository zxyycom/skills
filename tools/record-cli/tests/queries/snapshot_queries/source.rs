use super::*;

#[test]
fn decision_show_rejects_mismatched_identity_and_keeps_current_body() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("docs/decisions");
    fs::create_dir_all(&directory).unwrap();
    let bytes = fixture(
        "decisions",
        json!({"260101-one":{"name":"one","sourcePath":"260101-one.md","title":"A clear title","status":"active","alignment":"aligned","createdAt":"2026-01-01T00:00:00Z","purpose":"A clear purpose","background":"Clear background","decision":"A clear decision","tags":["topic"],"relations":[]}}),
    );
    let snapshot = QuerySnapshot::new(parse_index(&bytes, &decision::Definition).unwrap());
    let root_handle = record_cli::source::open_root(root.path()).unwrap();
    let path = directory.join("260101-one.md");
    let body = "---\nid: 260101-one\n---\nNot a valid full decision, but readable.\n";
    fs::write(&path, body).unwrap();
    let result = dq::show(&root_handle, "docs/decisions", &snapshot, "one").unwrap();
    assert_eq!(result.body, body);
    assert_eq!(result.warnings.len(), 1);
    fs::write(&path, "---\nid: 260101-other\n---\nBody\n").unwrap();
    assert!(dq::show(&root_handle, "docs/decisions", &snapshot, "one").is_err());
}
