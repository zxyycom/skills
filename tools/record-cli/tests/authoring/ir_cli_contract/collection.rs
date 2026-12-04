use super::*;

#[test]
fn investigation_publish_rejects_missing_index_when_formal_sources_exist() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path();
    let dir = root.join("docs/investigations");
    fs::create_dir_all(&dir).unwrap();
    let old = ready_report("261106-old", "relations: []", "");
    let candidate = ready_report("261106-next", "relations: []", "");
    fs::write(dir.join("old.md"), &old).unwrap();
    fs::write(dir.join("_candidate.261106-next"), &candidate).unwrap();
    let index = dir.join("investigation-index.json");
    let out = run(root, &["publish", "next"]);
    let response: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{response}");
    assert_eq!(response["error"]["code"], "index-missing");
    assert_eq!(fs::read_to_string(dir.join("old.md")).unwrap(), old);
    assert_eq!(
        fs::read_to_string(dir.join("_candidate.261106-next")).unwrap(),
        candidate
    );
    assert!(!dir.join("261106-next.md").exists());
    assert!(!index.exists());
}
