use super::*;

#[test]
fn published_receipt_with_missing_display_evidence_is_unknown_not_a_new_import() {
    let f = Fixture::new();
    submit(&f, AUTO);
    let index = f.probe.borrow().path.join("index.json");
    let mut envelope: Value = serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
    envelope["payload"]["manifest"]
        .as_object_mut()
        .unwrap()
        .remove("cardPlans");
    let payload = envelope["payload"].to_string();
    fs::write(
        &index,
        format!(
            r#"{{"format":"resource-records-fixed-index-v1","sha256":"{}","payload":{payload}}}"#,
            sha(payload.as_bytes())
        ),
    )
    .unwrap();
    let before = (f.probe.borrow().adds, f.probe.borrow().replacements);
    let result = apply_batch(&f, AUTO);
    assert_eq!(result["operations"][0]["status"], "unknown", "{result}");
    assert_eq!(
        result["operations"][0]["evidence"]["indexPublished"], true,
        "{result}"
    );
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        before
    );
    let changed = apply_batch(&f, &AUTO.replace("title: First", "title: Changed"));
    assert!(
        changed["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("REQUEST_CONFLICT"),
        "{changed}"
    );
}

#[test]
fn empty_card_ids_cannot_hide_published_display_evidence() {
    let f = Fixture::new();
    submit(&f, AUTO);
    let index = f.probe.borrow().path.join("index.json");
    let mut envelope: Value = serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
    envelope["payload"]["manifest"]["receipts"]["seed-one"]["cardIds"] = json!([]);
    let payload = envelope["payload"].to_string();
    fs::write(
        &index,
        format!(
            r#"{{"format":"resource-records-fixed-index-v1","sha256":"{}","payload":{payload}}}"#,
            sha(payload.as_bytes())
        ),
    )
    .unwrap();
    let before = (f.probe.borrow().adds, f.probe.borrow().replacements);
    let result = apply_batch(&f, AUTO);
    assert_eq!(result["operations"][0]["status"], "unknown", "{result}");
    assert_eq!(
        result["operations"][0]["evidence"]["indexPublished"], true,
        "{result}"
    );
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        before
    );
}

fn apply_batch(f: &Fixture, yaml: &str) -> Value {
    let request = crate::resource_records::batch::Request::parse(yaml).unwrap();
    let target = crate::resource_records::batch::Target {
        library_id: "fixture".into(),
        library_path: f.probe.borrow().path.clone(),
    };
    serde_json::to_value(
        crate::resource_records::batch::apply_checked(
            &request,
            &f.tmp.path().join("request.yaml"),
            &target,
            &mut f.reopen_fixed(),
            None,
        )
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn single_batch_identity_preview_digest_authorizes_apply_and_replay() {
    let f = Fixture::new();
    let yaml = "library_id: fixture\nrequest_id: single-batch\noperations:\n  - {action: register, target_id: auto, title: First, source: unique-file-name.png}\n";
    let request = crate::resource_records::batch::Request::parse(yaml).unwrap();
    let target = crate::resource_records::batch::Target {
        library_id: "fixture".into(),
        library_path: f.probe.borrow().path.clone(),
    };
    let path = f.tmp.path().join("request.yaml");
    let preview =
        crate::resource_records::batch::preview(&request, &path, &target, &mut f.reopen_fixed())
            .unwrap();
    let digest = preview["planDigest"].as_str().unwrap();
    let apply = || {
        serde_json::to_value(
            crate::resource_records::batch::apply_checked(
                &request,
                &path,
                &target,
                &mut f.reopen_fixed(),
                Some(digest),
            )
            .unwrap(),
        )
        .unwrap()
    };
    let first = apply();
    assert_eq!(first["status"], "applied", "{first}");
    let index: Value =
        serde_json::from_slice(&fs::read(f.probe.borrow().path.join("index.json")).unwrap())
            .unwrap();
    let receipts = index["payload"]["manifest"]["receipts"]
        .as_object()
        .unwrap();
    assert_eq!(receipts.len(), 1);
    let saved = receipts.values().next().unwrap();
    assert_eq!(saved["planDigest"], digest);
    let replay_preview =
        crate::resource_records::batch::preview(&request, &path, &target, &mut f.reopen_fixed())
            .unwrap();
    assert_eq!(replay_preview["planDigest"], digest);
    assert_eq!(replay_preview["replayed"], true);
    let replay = apply();
    assert_eq!(replay["status"], "applied");
    assert_eq!(
        replay["operations"][0]["evidence"]["result"],
        saved["summary"]
    );
    assert_eq!(f.probe.borrow().adds, 1);
}

#[test]
fn batch_registration_allocates_sequentially_and_replays_without_duplicate_writes() {
    let f = Fixture::new();
    fs::write(f.tmp.path().join("second.png"), b"second").unwrap();
    let yaml = "library_id: fixture\nrequest_id: batch-one\noperations:\n  - {action: register, target_id: auto, title: First, source: unique-file-name.png}\n  - {action: register, target_id: auto, title: Second, source: second.png}\n  - {action: register, successor_of: '1@v1', target_id: '73', set: {title: Evolved}, make_current: true}\n  - {action: register, successor_of: '73@v2', target_id: auto, make_current: true}\n";
    let result = apply_batch(&f, yaml);
    assert_eq!(result["status"], "applied", "{result}");
    for (i, reference) in ["1@v1", "2@v1", "73@v2", "74@v3"].iter().enumerate() {
        assert_eq!(
            result["operations"][i]["evidence"]["result"]["ref"], *reference,
            "{result}"
        );
    }
    let counts = (f.probe.borrow().adds, f.probe.borrow().replacements);
    let replay = apply_batch(&f, yaml);
    assert_eq!(replay["status"], "applied", "{replay}");
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        counts
    );
    let changed = apply_batch(&f, &yaml.replace("title: Second", "title: Changed"));
    assert_eq!(
        changed["operations"][0]["status"], "not-applied",
        "{changed}"
    );
    assert!(
        changed["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("REQUEST_CONFLICT")
    );
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        counts
    );
    fs::write(f.tmp.path().join("second.png"), b"changed bytes").unwrap();
    let changed_source = apply_batch(&f, yaml);
    assert!(
        changed_source["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("REQUEST_CONFLICT"),
        "{changed_source}"
    );
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        counts
    );
}

#[test]
fn batch_partial_failure_replays_prefix_without_duplicate_import() {
    let f = Fixture::new();
    let yaml = "library_id: fixture\nrequest_id: batch-partial\noperations:\n  - {action: register, target_id: auto, title: First, source: unique-file-name.png}\n  - {action: register, successor_of: '1@v2', target_id: '73', make_current: true}\n  - {action: register, successor_of: '73@v3', make_current: true}\n";
    let first = apply_batch(&f, yaml);
    assert_eq!(first["operations"][0]["status"], "applied", "{first}");
    assert_eq!(first["operations"][1]["status"], "not-applied", "{first}");
    assert_eq!(first["operations"][2]["status"], "not-executed", "{first}");
    submit(&f, RENAME); // Independently supply the missing predecessor.
    let adds = f.probe.borrow().adds;
    let replay = apply_batch(&f, yaml);
    assert_eq!(replay["status"], "applied", "{replay}");
    assert_eq!(
        replay["operations"][1]["evidence"]["result"]["ref"],
        "73@v3"
    );
    assert_eq!(
        replay["operations"][2]["evidence"]["result"]["ref"],
        "73@v4"
    );
    assert_eq!(f.probe.borrow().adds, adds);
}

#[test]
fn batch_replay_advances_to_recover_later_pending_display() {
    let f = Fixture::new();
    let yaml = "library_id: fixture\nrequest_id: batch-display\noperations:\n  - {action: register, target_id: auto, title: First, source: unique-file-name.png}\n  - {action: register, successor_of: '1@v2', set: {title: Third}, make_current: true}\n";
    let first = apply_batch(&f, yaml);
    assert_eq!(first["operations"][0]["status"], "applied", "{first}");
    assert_eq!(first["operations"][1]["status"], "not-applied", "{first}");
    submit(&f, RENAME);
    f.probe.borrow_mut().fail_display = true;
    let interrupted = apply_batch(&f, yaml);
    assert_eq!(
        interrupted["operations"][1]["status"], "unknown",
        "{interrupted}"
    );
    let still_pending = apply_batch(&f, yaml);
    assert_eq!(
        still_pending["operations"][0]["status"], "applied",
        "{still_pending}"
    );
    assert_eq!(
        still_pending["operations"][0]["evidence"]["displayDelegatedToLaterBatchItem"],
        json!(["CARD-1"])
    );
    assert_eq!(
        still_pending["operations"][1]["status"], "unknown",
        "{still_pending}"
    );
    let counts = (f.probe.borrow().adds, f.probe.borrow().replacements);
    f.probe.borrow_mut().fail_display = false;
    let recovered = apply_batch(&f, yaml);
    assert_eq!(recovered["status"], "applied", "{recovered}");
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        counts
    );
}

#[test]
fn batch_unknown_add_never_reimports_and_resumes_verified_suffix() {
    let f = Fixture::new();
    let yaml = "library_id: fixture\nrequest_id: batch-unknown\noperations:\n  - {action: register, target_id: auto, title: First, source: unique-file-name.png}\n  - {action: register, successor_of: '1@v1', make_current: true}\n";
    f.probe.borrow_mut().fail_add_receipt = true;
    let interrupted = apply_batch(&f, yaml);
    assert_eq!(
        interrupted["operations"][0]["status"], "unknown",
        "{interrupted}"
    );
    assert_eq!(
        interrupted["operations"][1]["status"], "not-executed",
        "{interrupted}"
    );
    assert_eq!(f.probe.borrow().adds, 1);
    f.probe.borrow_mut().fail_add_receipt = false;
    let resumed = apply_batch(&f, yaml);
    assert_eq!(resumed["status"], "applied", "{resumed}");
    assert_eq!(
        resumed["operations"][1]["evidence"]["result"]["ref"],
        "1@v2"
    );
    assert_eq!(f.probe.borrow().adds, 1);
}
