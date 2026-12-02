//! Second-phase publication regressions at the real batch and query boundaries.
use super::*;
use crate::resource_records::cli::query_probe;

fn legacy(f: &Fixture, versions: Vec<Value>, relations: Value) {
    let m = json!({"schemaVersion":1,"libraryId":"fixture","resources":[{"id":"1","title":"First","versions":versions}],"relations":relations});
    let m = crate::resource_records::eagle::write::migration_baseline(&m).unwrap();
    let payload = json!({"itemId":"FIXED","parent":null,"manifest":m}).to_string();
    let envelope = format!(
        r#"{{"format":"resource-records-fixed-index-v1","sha256":"{}","payload":{payload}}}"#,
        sha(payload.as_bytes())
    );
    fs::write(f.probe.borrow().path.join("index.json"), envelope).unwrap();
}

fn original(f: &Fixture, id: &str, reference: &str) -> Value {
    let digest = sha(id.as_bytes());
    let path = f.probe.borrow().path.join(format!("{id}.png"));
    fs::write(&path, id.as_bytes()).unwrap();
    let note =
        json!({"libraryId":"fixture","format":OBJECT_TAG,"key":id,"ref":reference,"sha256":digest});
    f.probe.borrow_mut().items.push(json!({"id":id,"name":"1","tags":[OBJECT_TAG],"isDeleted":false,"filePath":path,"annotation":note.to_string()}));
    json!({"objectId":id,"ref":reference,"registrationKey":id,"sha256":digest})
}

fn shown_note(f: &Fixture, id: &str) -> Value {
    let p = f.probe.borrow();
    let card = p.items.iter().find(|i| i["id"] == id).unwrap();
    serde_json::from_str(card["annotation"].as_str().unwrap()).unwrap()
}

fn query(f: &Fixture, args: &[&str]) -> Result<Value, String> {
    let e = f.reopen_fixed();
    query_probe(&e, &e.library, args)
}

#[test]
fn published_primary_refs_fetch_the_registered_bytes_in_single_and_multi_file_versions() {
    for multi in [false, true] {
        let f = Fixture::new();
        let mut v = json!({"id":"v1","file":original(&f,"PRIMARY","1@v1")});
        if multi {
            let mut side = original(&f, "SIDE", "1@v1#aux");
            side["id"] = json!("aux");
            v["members"] = json!([side]);
        }
        legacy(&f, vec![v], json!([]));
        let preview = submit(&f, RENAME);
        let manifest = f.reopen_fixed().load().unwrap().manifest;
        let summary = &manifest["receipts"]["rename-one"]["summary"];
        let note = shown_note(&f, "PRIMARY");
        let want = if multi { "1@v2/main" } else { "1@v2" };
        assert_eq!(preview["summary"]["members"][0]["ref"], want);
        assert_eq!(summary["members"][0]["ref"], want);
        assert_eq!(note["versions"][1]["ref"], want);
        assert_eq!(note["ref"], "1@v1");
        assert_eq!(note["key"], "PRIMARY");
        let stored = &manifest["resources"][0]["versions"][1]["file"];
        assert_eq!(stored["registrationKey"], "PRIMARY");
        assert_eq!(stored["originRef"], "1@v1");
        let rows = summary["members"].as_array().unwrap();
        assert_eq!(rows.len(), if multi { 2 } else { 1 });
        for (row, bytes) in rows.iter().zip(["PRIMARY", "SIDE"]) {
            f.assert_fetch_bytes(row["ref"].as_str().unwrap(), bytes.as_bytes());
        }
        if multi {
            assert_eq!(summary["members"][1]["ref"], "1@v2/aux");
            assert!(f.fetch("1@v2").unwrap_err().contains("no single-file"));
        }
        assert_eq!(f.probe.borrow().adds, 0);
    }
}

#[test]
fn retry_of_invisible_pending_add_is_unknown_but_competing_request_is_not_applied() {
    let f = Fixture::new();
    let preview = run(&f, AUTO, None).unwrap();
    let digest = preview["planDigest"].as_str().unwrap();
    f.probe.borrow_mut().fail_before_add = true;
    assert_eq!(
        run(&f, AUTO, Some(digest)).unwrap()["operations"][0]["status"],
        "unknown"
    );
    f.probe.borrow_mut().fail_before_add = false;
    let before = f.reopen_fixed().load().unwrap();
    assert!(before.manifest["pendingImports"]["seed-one"].is_object());
    let again = run(&f, AUTO, Some(digest)).unwrap();
    assert_eq!(again["operations"][0]["status"], "unknown", "{again}");
    assert!(
        again["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .starts_with("Eagle IMPORT_UNCONFIRMED:")
    );
    let other = run(&f, &AUTO.replace("seed-one", "competing"), Some(digest)).unwrap();
    assert_eq!(other["operations"][0]["status"], "not-applied", "{other}");
    assert_eq!(f.reopen_fixed().load().unwrap().revision, before.revision);
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        (1, 1)
    );

    // Preserve legacy missing/null forms, but never accept malformed durable
    // reservations that could change allocation or recovery decisions.
    let index = f.probe.borrow().path.join("index.json");
    let original: Value = serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
    for (field, value, accepted) in [
        ("autoNumber", None, true),
        ("autoNumber", Some(json!(false)), true),
        ("autoNumber", Some(Value::Null), false),
        ("autoNumber", Some(json!("true")), false),
        ("versionLineage", None, true),
        ("versionLineage", Some(Value::Null), true),
        ("versionLineage", Some(json!("42")), true),
        ("versionLineage", Some(json!(1)), false),
        ("versionLineage", Some(json!({})), false),
        ("versionLineage", Some(json!("")), false),
        ("versionLineage", Some(json!("42@v1")), false),
    ] {
        let mut envelope = original.clone();
        let pending = envelope["payload"]["manifest"]["pendingImports"]["seed-one"]
            .as_object_mut()
            .unwrap();
        if let Some(value) = value {
            pending.insert(field.into(), value);
        } else {
            pending.shift_remove(field);
        }
        envelope["sha256"] = json!(sha(envelope["payload"].to_string().as_bytes()));
        let bytes = envelope.to_string();
        fs::write(&index, &bytes).unwrap();
        let loaded = f.reopen_fixed().load();
        if accepted {
            assert!(loaded.is_ok(), "{field}: {}", loaded.err().unwrap());
        } else {
            assert!(loaded.err().unwrap().contains("INVALID_INDEX"), "{field}");
        }
        assert_eq!(fs::read(&index).unwrap(), bytes.as_bytes());
        assert_eq!(
            (f.probe.borrow().adds, f.probe.borrow().replacements),
            (1, 1)
        );
    }
}

// Control: the same tag hit in a library that has never attempted Add.
fn assert_unverified_without_intent(orphan: &Value, digest: &str) {
    let fresh = Fixture::new();
    fresh
        .probe
        .borrow_mut()
        .items
        .push(json!({"id":orphan["id"],"tags":orphan["tags"]}));
    fresh.probe.borrow_mut().hidden_by_id = Some(orphan["id"].as_str().unwrap().to_owned());
    let guard = run(&fresh, AUTO, Some(digest)).unwrap();
    assert_eq!(guard["operations"][0]["status"], "not-applied");
    assert!(
        guard["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .starts_with("Eagle OBJECT_UNVERIFIED:")
    );
    assert_eq!(
        (fresh.probe.borrow().adds, fresh.probe.borrow().replacements),
        (0, 0)
    );
}

#[test]
fn tag_hit_without_id_readback_is_unknown_only_for_its_confirmed_intent() {
    let f = Fixture::new();
    let preview = run(&f, AUTO, None).unwrap();
    let digest = preview["planDigest"].as_str().unwrap();
    f.probe.borrow_mut().fail_add_receipt = true;
    assert_eq!(
        run(&f, AUTO, Some(digest)).unwrap()["operations"][0]["status"],
        "unknown"
    );
    let pending = f.reopen_fixed().load().unwrap();
    assert!(pending.manifest["pendingImports"]["seed-one"].is_object());
    let orphan = f.probe.borrow().items[1].clone();
    f.probe.borrow_mut().hidden_by_id = Some(orphan["id"].as_str().unwrap().to_owned());
    assert_unverified_without_intent(&orphan, digest);

    let other = run(&f, &AUTO.replace("seed-one", "competing"), Some(digest)).unwrap();
    assert_eq!(other["operations"][0]["status"], "not-applied");
    let retry = run(&f, AUTO, Some(digest)).unwrap();
    assert_eq!(retry["operations"][0]["status"], "unknown", "{retry}");
    assert!(
        retry["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .starts_with("Eagle IMPORT_UNCONFIRMED:")
    );
    assert_eq!(f.reopen_fixed().load().unwrap().revision, pending.revision);
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        (1, 1)
    );

    let f = Fixture::new();
    let digest = run(&f, AUTO, None).unwrap()["planDigest"]
        .as_str()
        .unwrap()
        .to_owned();
    f.probe.borrow_mut().fail_add_receipt = true;
    assert_eq!(
        run(&f, AUTO, Some(&digest)).unwrap()["operations"][0]["status"],
        "unknown"
    );
    f.probe.borrow_mut().fail_add_receipt = false;
    f.probe.borrow_mut().fail_tag_query = true;
    let retry = run(&f, AUTO, Some(&digest)).unwrap();
    assert_eq!(retry["operations"][0]["status"], "unknown", "{retry}");
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        (1, 1)
    );
}

#[test]
fn reserved_card_tags_stop_preview_and_apply_before_intent_or_add() {
    let f = Fixture::new();
    let before = f.reopen_fixed().load().unwrap().revision;
    for tag in [
        "rr-fixed-trial-seed-demo",
        "RR-FIXED-TRIAL-SEED-mixed",
        "RR-PENDING-demo",
        "RR-REGISTRATION-demo",
        RECORD_TAG,
        HEAD_TAG,
        REVISION_TAG,
        OBJECT_TAG,
    ] {
        let q = AUTO.replace("title: First", &format!("title: First, tags: [{tag}]"));
        assert!(
            run(&f, &q, None)
                .unwrap_err()
                .contains("reserved storage tag")
        );
        let apply = run(&f, &q, Some(&"0".repeat(64))).unwrap();
        assert_eq!(apply["operations"][0]["status"], "not-applied");
        assert!(
            apply["operations"][0]["reason"]
                .as_str()
                .unwrap()
                .contains("reserved storage tag")
        );
    }
    let after = f.reopen_fixed().load().unwrap();
    assert_eq!(after.revision, before);
    assert!(after.manifest.get("pendingImports").is_none());
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        (0, 0)
    );
}

fn assert_immutable_parent(f: &Fixture, edit: &str) {
    let yaml = format!("library_id: fixture\noperations:\n  - {{{edit}}}\n");
    assert!(
        run(f, &yaml, None)
            .unwrap_err()
            .contains("parent is immutable")
    );
    let apply = run(f, &yaml, Some(&"0".repeat(64))).unwrap();
    assert_eq!(apply["operations"][0]["status"], "not-applied");
    assert!(
        apply["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("parent is immutable")
    );
}

#[test]
fn migrated_parent_cannot_be_removed_or_rewritten_before_or_after_upgrade() {
    let f = Fixture::new();
    legacy(
        &f,
        vec![json!({"id":"v1"}), json!({"id":"v2"})],
        json!([{"id":"history","type":"version-parent","from":"1@v2","to":"1@v1","evidence":"original"}]),
    );
    for migrated in [false, true] {
        if migrated {
            submit(
                &f,
                "library_id: fixture\noperations:\n  - {action: metadata-update, ref: '1@v1', expected: {title: First}, set: {title: Old}}\n",
            );
        }
        let before = f.reopen_fixed().load().unwrap();
        assert_eq!(before.manifest["schemaVersion"], 2);
        for edit in [
            "action: relation-remove, id: history",
            "action: relation-update, id: history, to: '1@v2'",
        ] {
            assert_immutable_parent(&f, edit);
        }
        let e = f.reopen_fixed();
        assert_eq!(e.load().unwrap().revision, before.revision);
        use crate::resource_records::projection::ReadAdapter;
        let state = e.current().unwrap();
        let mut edges = state
            .edges
            .iter()
            .filter(|edge| edge.from == "1@v2" && edge.kind == "version-parent");
        let edge = edges.next().unwrap();
        assert_eq!(edge.to.as_deref(), Some("1@v1"));
        assert_eq!(edge.id.as_deref(), Some("history"));
        assert!(edges.next().is_none());
    }
}

#[test]
fn inactive_successor_is_false_while_legacy_current_is_unknown_in_cards_receipt_and_show() {
    let f = Fixture::new();
    legacy(
        &f,
        vec![
            json!({"id":"v1","file":original(&f,"PRIMARY","1@v1")}),
            json!({"id":"v2","file":original(&f,"OTHER","1@v2")}),
        ],
        json!([]),
    );
    let yaml = RENAME.replace("make_current: true", "make_current: false");
    let preview = submit(&f, &yaml);
    let manifest = f.reopen_fixed().load().unwrap().manifest;
    assert_eq!(manifest["currentByLineage"], json!({}));
    let receipt = &manifest["receipts"]["rename-one"]["summary"];
    assert_eq!(preview["summary"]["isCurrent"], false);
    assert_eq!(receipt["isCurrent"], false);
    assert!(receipt["currentRef"].is_null());
    assert_eq!(receipt["ref"], "1@v3");
    for (r, want) in [
        ("1@v1", Value::Null),
        ("1@v2", Value::Null),
        ("1@v3", json!(false)),
    ] {
        assert_eq!(
            query(&f, &["show", r]).unwrap()["selected"].get("current"),
            Some(&want)
        );
    }
    let displayed = shown_note(&f, "PRIMARY");
    assert_eq!(displayed["versions"][0].get("current"), Some(&Value::Null));
    assert_eq!(displayed["versions"][1]["ref"], "1@v3");
    assert_eq!(displayed["versions"][1]["current"], false);
    let active = RENAME
        .replace("rename-one", "activate")
        .replace("1@v1", "1@v3");
    assert_eq!(submit(&f, &active)["summary"]["isCurrent"], true);
    assert_eq!(
        query(&f, &["show", "1@v1"]).unwrap()["selected"]["current"],
        false
    );
    assert_eq!(
        query(&f, &["show", "1@v4"]).unwrap()["selected"]["current"],
        true
    );
}
