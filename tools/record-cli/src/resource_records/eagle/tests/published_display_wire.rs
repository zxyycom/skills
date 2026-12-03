use super::*;

#[test]
fn published_display_serializes_full_patch_and_preserves_absence() {
    let body = "# 作品😀\r\n----- 原文 -----\n".repeat(900);
    let complete = json!({"id":"A","name":"新标题😀","tags":["业务","rr-registration-fixture"],"annotation":body});
    let annotation_only = json!({"id":"A","annotation":""});
    let clear_tags = json!({"id":"A","tags":[]});
    for target in [complete, annotation_only, clear_tags] {
        let mut input = target.clone();
        input["folders"] = json!(["untouched"]);
        input["star"] = json!(5);
        let request = wire_request(Tool::WebUpdate, input).unwrap();
        assert_eq!(request.address, WEB_ADDRESS);
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/api/v2/item/update");
        assert!(request.body.is_ascii());
        assert_eq!(
            serde_json::from_str::<Value>(&request.body).unwrap(),
            target
        );
    }
    assert!(wire_request(Tool::WebUpdate, json!({"id":"A"})).is_err());
    assert!(wire_request(Tool::WebUpdate, json!({"id":"A","tags":[4]})).is_err());
}
