use super::*;
mod auto_handoff;
mod fixture;
use fixture::*;

fn binding(id: &str, origin: &str) -> Value {
    json!({"objectId":id,"itemId":id,"originRef":origin,"registrationKey":KEY,
        "sha256":DIGEST,"filename":"original.png"})
}

fn version(id: &str, title: &str, tags: Value, body: &str, file: Value) -> Value {
    let mut v = json!({"id":id,"snapshot":{"title":title,"tags":tags,"collections":[],"uses":[],"body":body}});
    if !file.is_null() {
        v["file"] = file;
    }
    v
}

fn record(id: &str, lineage: &str, versions: Vec<Value>) -> Value {
    json!({"id":id,"lineageId":lineage,"versions":versions})
}

fn manifest(resources: Vec<Value>, current: Value) -> Value {
    json!({"schemaVersion":2,"libraryId":LIB,"currentByLineage":current,"resources":resources,"receipts":{}})
}

fn outcome_for(results: &[DisplayResult], id: &str) -> Value {
    json!(results.iter().find(|r| r.item_id == id).unwrap())
}

#[test]
fn single_display_is_exact_and_never_adopts_unbound_or_alias_items() {
    let (fixture, eagle, _temp) = Fixture::new();
    let marker = format!("rr-registration-{}", sha(KEY.as_bytes()));
    fixture.add(
        "A",
        "manual annotation",
        json!(["manual", OBJECT_TAG, marker]),
    );
    fixture.add("UNBOUND", "manual annotation", json!(["manual"]));
    let unbound = fixture.0.borrow().items["UNBOUND"].clone();
    assert_eq!(unbound["name"], fixture.0.borrow().items["A"]["name"]);
    let original = "\r\n# 标题😀\n----- 分隔正文 -----\n\n";
    let mut alias = version("v1", "Pack", json!([]), "not an extra section", Value::Null);
    alias["pack"] = json!([{"id":"asset","target":"1@v1","sha256":DIGEST,"objectId":"UNBOUND"}]);
    let mut virtual_version = alias.clone();
    virtual_version.as_object_mut().unwrap().remove("pack");
    let snapshot = manifest(
        vec![
            record(
                "1",
                "1",
                vec![version(
                    "v1",
                    "新名称",
                    json!(["selected"]),
                    original,
                    binding("A", "1@v1"),
                )],
            ),
            record("pack", "pack", vec![alias]),
            record("virtual", "virtual", vec![virtual_version]),
        ],
        json!({}),
    );
    let results = eagle.sync_published_display(&snapshot, "FIXED").unwrap();
    assert_eq!(
        json!(results),
        json!([{"itemId":"A","status":"submitted","nameTags":"submitted"}])
    );
    let state = fixture.0.borrow();
    assert!(
        state
            .calls
            .iter()
            .skip_while(|tool| !matches!(tool, Tool::WebUpdate))
            .all(|tool| !matches!(tool, Tool::WebCard)),
        "unexpected card readback: {:?}",
        state.calls
    );
    assert_eq!(
        state.attempts,
        [
            json!({"id":"A","name":"新名称","tags":["selected",OBJECT_TAG,marker],"annotation":original})
        ]
    );
    assert_eq!(state.items["A"]["annotation"], original);
    assert_eq!(state.items["A"]["folders"], json!(["untouched"]));
    assert_eq!(
        state.items["A"]["filePath"],
        "intentionally-unavailable.png"
    );
    assert_eq!(state.items["UNBOUND"], unbound);
}

#[test]
fn shared_display_orders_exact_versions_and_omits_ambiguous_fields() {
    // A limit on each version must not cap their combined annotation.
    let long = "😀".repeat(1000);
    let repeated = "正文\n----- 不能转义 -----\n";
    let mut old = version("v2", "早期", json!(["old"]), repeated, binding("A", "1@v2"));
    old["members"] = json!([binding("A", "1@v2"), binding("A", "1@v2")]);
    let first = record(
        "1",
        "1",
        vec![
            version(
                "v10",
                "另一版",
                json!(["other"]),
                repeated,
                binding("A", "1@v2"),
            ),
            old,
        ],
    );
    let mut different = binding("A", "2@v1");
    different["registrationKey"] =
        json!("second independent binding with the same original fingerprint");
    let second = record(
        "2",
        "2",
        vec![version("v1", "后继", json!(["now"]), &long, different)],
    );
    let patch = |snapshot: Value| {
        let cards = cards(&snapshot).unwrap();
        json!(cards["A"].patch(vec![]))
    };
    let unique = manifest(vec![second.clone(), first.clone()], json!({"2":"2@v1"}));
    assert_eq!(
        patch(unique),
        json!({"name":"后继","tags":["now"],"annotation":format!(
            "----- 后继（2@v1，当前） -----\n{long}\n\n----- 另一版（1@v10） -----\n{repeated}\n\n----- 早期（1@v2） -----\n{repeated}"
        )})
    );
    for heads in [json!({"1":"1@v2","2":"2@v1"}), json!({})] {
        let ambiguous = manifest(vec![first.clone(), second.clone()], heads);
        assert_eq!(
            patch(ambiguous),
            json!({"annotation":format!(
                "----- 另一版（1@v10） -----\n{repeated}\n\n----- 早期（1@v2） -----\n{repeated}\n\n----- 后继（2@v1） -----\n{long}"
            )})
        );
    }
}

#[test]
fn recognized_legacy_identity_needs_matching_filename_and_receipt_before_erasure() {
    let (fixture, eagle, _temp) = Fixture::new();
    let key = format!(
        "resource-next:request:v2:{}",
        sha(json!([LIB, "request"]).to_string().as_bytes())
    );
    let marker = format!("rr-registration-{}", sha(key.as_bytes()));
    let note = json!({"format":OBJECT_TAG,"libraryId":LIB,"key":key,"ref":"1@v1",
        "sha256":DIGEST,"filename":"original.png","requestHash":REQUEST_HASH,"versions":[]});
    fixture.add("A", &note.to_string(), json!([marker, OBJECT_TAG]));
    let mut file = binding("A", "1@v1");
    file["registrationKey"] = json!(key);
    let mut snapshot = manifest(
        vec![record(
            "1",
            "1",
            vec![version("v1", "Title", json!([]), "", file)],
        )],
        json!({}),
    );
    let failed = |snapshot: &Value| {
        let results = eagle.sync_published_display(snapshot, "FIXED").unwrap();
        let result = outcome_for(&results, "A");
        assert_eq!(result["status"], "notSubmitted");
        assert!(
            result["detail"]
                .as_str()
                .unwrap()
                .contains("DISPLAY_IDENTITY_UNPRESERVED")
        );
        assert!(fixture.0.borrow().attempts.is_empty());
        assert_eq!(
            fixture.0.borrow().items["A"]["annotation"],
            note.to_string()
        );
    };
    failed(&snapshot);
    snapshot["receipts"]["request"] =
        json!({"requestHash":REQUEST_HASH,"summary":{"ref":"1@v1"},"cardIds":["A"]});
    snapshot["resources"][0]["versions"][0]["file"]["filename"] = json!("other.png");
    failed(&snapshot);
    snapshot["resources"][0]["versions"][0]["file"]["filename"] = json!("original.png");
    assert_eq!(
        outcome_for(
            &eagle.sync_published_display(&snapshot, "FIXED").unwrap(),
            "A"
        )["status"],
        "submitted"
    );
    assert_eq!(fixture.0.borrow().items["A"]["annotation"], "");
    assert_eq!(
        fixture.0.borrow().items["A"]["tags"],
        json!([marker, OBJECT_TAG])
    );
    assert_eq!(
        eagle.sync_published_display(&snapshot, "FIXED").unwrap()[0].outcome,
        DisplayOutcome::Unchanged {
            name_tags: NameTags::Unchanged
        }
    );
    assert_eq!(fixture.0.borrow().attempts.len(), 1);

    // A newer import receipt can itself carry the authoritative original name.
    fixture.add("A", &note.to_string(), json!([marker, OBJECT_TAG]));
    snapshot["resources"][0]["versions"][0]["file"]
        .as_object_mut()
        .unwrap()
        .remove("filename");
    snapshot["receipts"]["request"] = json!({"requestHash":REQUEST_HASH,"summary":{"ref":"1@v1"},
        "import":{"itemId":"A","registrationKey":key,"sha256":DIGEST,"filename":"original.png"}});
    assert_eq!(
        outcome_for(
            &eagle.sync_published_display(&snapshot, "FIXED").unwrap(),
            "A"
        )["status"],
        "submitted"
    );
    assert_eq!(fixture.0.borrow().items["A"]["annotation"], "");
}

mod failure_fixture;
use failure_fixture::*;

#[test]
fn display_conflicts_and_partial_native_failures_are_reported_per_item() {
    let (fixture, eagle, _temp) = Fixture::new();
    let snapshot = partial_failures_snapshot(&fixture);
    let results = eagle.sync_published_display(&snapshot, "FIXED").unwrap();
    for id in ["AMBIGUOUS", "DELETED", "FIXED", "NOT-SENT"] {
        assert_eq!(outcome_for(&results, id)["status"], "notSubmitted", "{id}");
    }
    assert_eq!(outcome_for(&results, "REJECTED")["status"], "rejected");
    assert_eq!(outcome_for(&results, "LOST")["status"], "unknown");
    for id in ["TRUNCATED", "ZZ-OK"] {
        assert_eq!(outcome_for(&results, id)["status"], "submitted", "{id}");
    }
    assert_partial_writes(&fixture);
    fixture.0.borrow_mut().behaviors.clear();
    let retried = eagle.sync_published_display(&snapshot, "FIXED").unwrap();
    for id in ["LOST", "ZZ-OK"] {
        assert_eq!(outcome_for(&retried, id)["status"], "unchanged", "{id}");
    }
    for id in ["NOT-SENT", "REJECTED", "TRUNCATED"] {
        assert_eq!(outcome_for(&retried, id)["status"], "submitted", "{id}");
    }
    let state = fixture.0.borrow();
    for id in ["REJECTED", "TRUNCATED"] {
        assert_eq!(state.items[id]["annotation"], "exact body");
    }
    assert_eq!(
        state.attempts[5..]
            .iter()
            .map(|p| p["id"].as_str().unwrap())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(["NOT-SENT", "REJECTED", "TRUNCATED"])
    );
    assert_eq!(state.attempts.len(), 8);
}

#[test]
fn wrong_logical_library_and_active_library_switch_never_write() {
    let (fixture, eagle, _temp) = Fixture::new();
    fixture.add("A", "old", json!([]));
    let mut snapshot = manifest(
        vec![record(
            "1",
            "1",
            vec![version(
                "v1",
                "Title",
                json!([]),
                "new",
                binding("A", "1@v1"),
            )],
        )],
        json!({}),
    );
    snapshot["libraryId"] = json!("wrong target");
    assert!(
        eagle
            .sync_published_display(&snapshot, "FIXED")
            .unwrap_err()
            .contains("WRONG_LIBRARY")
    );
    snapshot["libraryId"] = json!(LIB);
    fixture.0.borrow_mut().switch_after_get = true;
    let results = eagle.sync_published_display(&snapshot, "FIXED").unwrap();
    assert_eq!(outcome_for(&results, "A")["status"], "notSubmitted");
    assert!(
        outcome_for(&results, "A")["detail"]
            .as_str()
            .unwrap()
            .contains("WRONG_LIBRARY")
    );
    assert!(fixture.0.borrow().attempts.is_empty());
}
