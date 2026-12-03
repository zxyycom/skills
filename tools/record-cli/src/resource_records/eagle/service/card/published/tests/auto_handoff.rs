use super::*;

const BODY: &str = "# 发布正文\n\n保持原样。\n";
const REQUEST_ID: &str = "auto-request";

fn competed_import() -> (Value, Value, Value) {
    let key = format!(
        "resource-next:request:v2:{}",
        sha(json!([LIB, REQUEST_ID]).to_string().as_bytes())
    );
    let note = json!({"format":OBJECT_TAG,"libraryId":LIB,"key":key,"ref":"11@v1",
        "sha256":DIGEST,"filename":"original.png","requestHash":REQUEST_HASH});
    let tags = json!([
        OBJECT_TAG,
        format!("rr-registration-{}", sha(key.as_bytes()))
    ]);
    let mut file = binding("A", "12@v1");
    file["registrationKey"] = json!(key);
    let mut snapshot = manifest(
        vec![record(
            "12",
            "12",
            vec![version("v1", "Published", json!([]), BODY, file)],
        )],
        json!({"12":"12@v1"}),
    );
    snapshot["receipts"][REQUEST_ID] = json!({
        "requestHash":REQUEST_HASH,"planDigest":"3".repeat(64),"summary":{"ref":"12@v1"},"cardIds":[],
        "import":{"observedRef":"11@v1","itemId":"A","registrationKey":key,
            "filename":"original.png","sha256":DIGEST}
    });
    (snapshot, note, tags)
}

#[test]
fn auto_handoff_uses_observed_and_published_refs() {
    let (fixture, eagle, _temp) = Fixture::new();
    let (snapshot, note, tags) = competed_import();
    fixture.add("A", &note.to_string(), tags.clone());

    let results = eagle.sync_published_display(&snapshot, "FIXED").unwrap();
    assert_eq!(
        json!(results),
        json!([{"itemId":"A","status":"succeeded","nameTags":"verified"}])
    );
    let state = fixture.0.borrow();
    assert_eq!(state.attempts.len(), 1);
    assert_eq!(state.items["A"]["annotation"], BODY);
    assert_eq!(state.items["A"]["tags"], tags);
}

#[test]
fn auto_handoff_preserves_note_when_evidence_disagrees() {
    let (fixture, eagle, _temp) = Fixture::new();
    let (snapshot, note, tags) = competed_import();
    let check = |scenario: &str, snapshot: &Value, raw: &str| {
        fixture.add("A", raw, tags.clone());
        let results = eagle.sync_published_display(snapshot, "FIXED").unwrap();
        let result = outcome_for(&results, "A");
        assert_eq!(result["status"], "failed", "{scenario}");
        assert!(
            result["detail"]
                .as_str()
                .unwrap()
                .contains("DISPLAY_IDENTITY_UNPRESERVED"),
            "{scenario}: {result}"
        );
        let state = fixture.0.borrow();
        assert!(state.attempts.is_empty(), "{scenario}");
        assert_eq!(state.items["A"]["annotation"], raw, "{scenario}");
    };
    let raw = note.to_string();
    for (field, wrong) in [
        ("observedRef", json!("12@v1")),
        ("itemId", json!("B")),
        ("registrationKey", json!("different-key")),
        ("filename", json!("different.png")),
        ("sha256", json!(format!("{}2", &DIGEST[..63]))),
    ] {
        let mut bad = snapshot.clone();
        bad["receipts"][REQUEST_ID]["import"][field] = wrong;
        check(field, &bad, &raw);
    }
    for (scenario, pointer, wrong) in [
        ("final ref", "/summary/ref", json!("11@v1")),
        ("request hash", "/requestHash", json!("4".repeat(64))),
    ] {
        let mut bad = snapshot.clone();
        *bad["receipts"][REQUEST_ID].pointer_mut(pointer).unwrap() = wrong;
        check(scenario, &bad, &raw);
    }
    let mut bad = snapshot.clone();
    bad["receipts"][REQUEST_ID]["import"]
        .as_object_mut()
        .unwrap()
        .shift_remove("observedRef");
    check("missing observed ref", &bad, &raw);
    bad["receipts"][REQUEST_ID]
        .as_object_mut()
        .unwrap()
        .shift_remove("import");
    bad["receipts"][REQUEST_ID]["cardIds"] = json!(["A"]);
    check("legacy receipt cannot explain a moved ref", &bad, &raw);

    let mut bad = snapshot.clone();
    let receipt = bad["receipts"]
        .as_object_mut()
        .unwrap()
        .shift_remove(REQUEST_ID)
        .unwrap();
    bad["receipts"]["different-request"] = receipt;
    check("receipt belongs to a different request", &bad, &raw);

    let mut unnamed = snapshot.clone();
    unnamed["resources"][0]["versions"][0]["file"]
        .as_object_mut()
        .unwrap()
        .shift_remove("filename");
    let mut unnamed_note = note.clone();
    unnamed_note
        .as_object_mut()
        .unwrap()
        .shift_remove("filename");
    check(
        "no matching source for receipt filename",
        &unnamed,
        &unnamed_note.to_string(),
    );

    for (field, wrong) in [
        ("libraryId", json!("different-library")),
        ("filename", json!("different.png")),
    ] {
        let mut bad = note.clone();
        bad[field] = wrong;
        check(field, &snapshot, &bad.to_string());
    }
}
