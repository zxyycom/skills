//! A successor must not turn an otherwise writable legacy prefix into a partial edit.
use super::*;
use serde_json::json;

#[test]
fn rejected_successor_preserves_legacy_prefix_and_frozen_project_selection() {
    let temp = fixture();
    let root = temp.path();
    successful_result(root, &["maintenance", "rebuild-index", "--apply"]);
    let before = |name: &str| fs::read(root.join("resources").join(name)).unwrap();
    let frozen = || [before("records/pack.md"), before("records/collection.md")];
    let selection = frozen();
    let base = before("records/base.md");
    let index = before("resource-index.json");
    let request = root.join("request.yaml");
    let prefix = "library_id: demo\noperations:\n  - {action: metadata-update, id: base, expected: {tags: []}, set: {tags: [approved]}}\n";
    let args = [
        "batch",
        "--request-file",
        request.to_str().unwrap(),
        "--apply",
        "--library-id",
        "demo",
    ];
    fs::write(&request, format!("{prefix}  - {{action: register, successor_of: 'base@v1', request_id: next, make_current: true}}\n")).unwrap();
    assert_error(root, &args, 1, &["batch request_id"]);
    assert_eq!(before("records/base.md"), base);
    assert_eq!(before("resource-index.json"), index);
    assert_eq!(frozen(), selection);

    // Positive control: the prefix really is writable by this adapter, not
    // merely rejected because the binding, tags or fixture was invalid.
    fs::write(&request, prefix).unwrap();
    assert_eq!(successful_result(root, &args)["status"], "applied");
    assert_eq!(
        successful_result(root, &["show", "base"])["record"]["tags"],
        json!(["approved"])
    );
    assert_eq!(frozen(), selection);
    successful_result(root, &["maintenance", "check-index"]);
}
