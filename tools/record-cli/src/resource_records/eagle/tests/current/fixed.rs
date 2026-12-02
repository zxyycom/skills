use super::*;

fn fixed_manifest(title: &str) -> Value {
    json!({"schemaVersion":2,"libraryId":"fixture","resources":[{"id":"R","title":title,"tags":["before"]}],"relations":[],"currentByLineage":{},"idHighWater":0,"receipts":{},"cardPlans":{}})
}

#[test]
fn fixed_index_commit_reads_same_id_and_ignores_legacy_candidate() {
    use super::fixture::ReplaceFixture;
    let f = Fixture::new();
    let original = f.fixed(&fixed_manifest("initial"));
    let query = f.reopen_fixed();
    let old = query.current().unwrap();
    {
        let mut p = f.probe.borrow_mut();
        p.items.push(
            json!({"id":"CANDIDATE","tags":["resource-records-revision-v1",
            format!("rr-pending-{}", &old.revision[..24])],"annotation":"unreadable"}),
        );
        p.replacement = Some(ReplaceFixture::SaveWithoutReceipt);
    }
    let mut writer = f.reopen_fixed();
    let op = metadata("before", "after");
    let plan = writer.prepare(&op, None).unwrap();
    writer.commit(&op, &plan).unwrap();
    let fresh = f.reopen_fixed().current().unwrap();
    assert_eq!(fresh.records[0].tags, ["after"]);
    assert!(
        fresh.records[0].versions.is_empty(),
        "the V1 record-level edit must not create a synthetic version"
    );
    let summary = plan.preview_fields().unwrap().2;
    assert_eq!(summary["metadataScope"], "record");
    assert!(summary["ref"].is_null());
    assert_eq!(fresh.revision, sha(&fs::read(original).unwrap()));
    assert_eq!(
        query.detail(&old, "R").unwrap()["resource"]["tags"],
        json!(["before"])
    );
    assert!(
        writer
            .commit(&op, &plan)
            .unwrap_err()
            .to_string()
            .contains("STALE_INDEX")
    );
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements, p.items.len()), (0, 1, 2));
    assert!(
        p.gets
            .iter()
            .all(|params| params["ids"] == json!(["FIXED"]))
    );
}

#[test]
fn fixed_index_refresh_reports_invalid_bytes_and_preserves_working_copy() {
    let f = Fixture::new();
    let original = f.fixed(&fixed_manifest("original"));
    let query = f.reopen_fixed();
    let old = query.current().unwrap();
    let before = fs::read(f.cache_file()).unwrap();
    let corrupted = String::from_utf8(before.clone())
        .unwrap()
        .replace("original", "tampered");
    fs::write(&original, corrupted).unwrap();
    assert!(
        f.reopen_fixed()
            .current()
            .err()
            .unwrap()
            .contains("FINGERPRINT_MISMATCH")
    );
    assert_eq!(fs::read(f.cache_file()).unwrap(), before);
    assert_eq!(
        query.detail(&old, "R").unwrap()["resource"]["title"],
        "original"
    );

    fs::remove_file(original).unwrap();
    assert!(
        f.reopen_fixed()
            .current()
            .err()
            .unwrap()
            .contains("INDEX_UNAVAILABLE")
    );
    assert_eq!(fs::read(f.cache_file()).unwrap(), before);
}

#[test]
fn legacy_versionless_collection_keeps_record_cas_but_cannot_supply_a_version() {
    let f = Fixture::writable_fixed(
        json!([{"id":"R","kind":"collection","title":"Collection","versions":[],"tags":["before"]}]),
    );
    let mut e = f.reopen_fixed();
    assert!(
        e.prepare(&metadata("wrong", "after"), None)
            .err()
            .unwrap()
            .to_string()
            .contains("PRECONDITION_FAILED")
    );
    let op = metadata("before", "after");
    let p = e.prepare(&op, None).unwrap();
    e.commit(&op, &p).unwrap();
    let exact = Operation::MetadataUpdateRef {
        reference: "R@v1".into(),
        expected: serde_json::from_value(json!({"title":"Collection"})).unwrap(),
        set: serde_json::from_value(json!({"title":"Do not create a version"})).unwrap(),
    };
    assert!(
        e.preview(&exact, None)
            .err()
            .unwrap()
            .to_string()
            .contains("INVALID_REFERENCE")
    );
    let m = f.reopen_fixed().load().unwrap().manifest;
    assert_eq!(m["resources"][0]["versions"], json!([]));
    assert_eq!(m["currentByLineage"], json!({}));
    assert_eq!(m["resources"][0]["tags"], json!(["after"]));
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        (0, 1)
    );
}

#[test]
fn fixed_index_rejection_requires_verified_old_bytes_and_settled_failure() {
    use super::fixture::ReplaceFixture::*;
    for (scenario, outcome) in [
        (RejectMissingSource, "not-applied"),
        (Unconfirmed, "unknown"),
        (RejectAfterDamage, "unknown"),
    ] {
        let f = Fixture::new();
        let original = f.fixed(&fixed_manifest("initial"));
        let prior = fs::read(&original).unwrap();
        let mut writer = f.reopen_fixed();
        f.probe.borrow_mut().replacement = Some(scenario);
        let request = Request::parse(
            "library_id: fixture
operations:
  - {action: metadata-update, id: R, expected: {tags: [before]}, set: {tags: [after]}}
  - {action: metadata-update, id: R, expected: {tags: [after]}, set: {tags: [later]}}
",
        )
        .unwrap();
        let target = Target {
            library_id: "fixture".into(),
            library_path: f.probe.borrow().path.clone(),
        };
        let report = batch::apply(
            &request,
            &f.tmp.path().join("request.yaml"),
            &target,
            &mut writer,
        )
        .unwrap();
        let output = serde_json::to_value(report).unwrap();
        assert_eq!(output["operations"][0]["status"], outcome, "{output}");
        assert_eq!(
            output["operations"][1]["status"], "not-executed",
            "{output}"
        );
        assert_eq!(f.probe.borrow().replacements, 1);
        if !matches!(scenario, RejectAfterDamage) {
            let fresh = f.reopen_fixed().current().unwrap();
            assert_eq!(fresh.revision, sha(&prior));
            assert_eq!(fs::read(original).unwrap(), prior);
        }
    }
}

#[test]
fn fixed_index_without_replacement_capability_refuses_before_mutation() {
    let f = Fixture::new();
    f.fixed(&fixed_manifest("initial"));
    let mut eagle = f.reopen_fixed();
    let op = metadata("before", "after");
    assert!(
        eagle
            .prepare(&op, None)
            .err()
            .unwrap()
            .to_string()
            .contains("replacement is disabled")
    );
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (0, 0));
}

#[test]
fn fixed_trial_bootstrap_adds_one_seed_in_nonempty_fixture_without_using_a_pointer() {
    let f = Fixture::new();
    let legacy = f.add_legacy(None, &fixed_manifest("existing legacy"));
    let old_item = f.probe.borrow().items[0].clone();
    let mut trial = f.reopen();
    trial.fixed_trial = true;
    assert!(trial.current().err().unwrap().contains("INDEX_REQUIRED"));
    assert_eq!(
        trial.initialize_current_index(false).unwrap()["status"],
        "ready"
    );
    assert_eq!(f.probe.borrow().adds, 0);
    let receipt = trial.initialize_current_index(true).unwrap();
    assert_eq!(receipt["itemId"], "CREATED-1");
    trial.fixed_index_id = Some(receipt["itemId"].as_str().unwrap().into());
    let loaded = trial.current().unwrap();
    assert!(loaded.records.is_empty());
    assert_eq!(receipt["revision"], loaded.revision);
    let p = f.probe.borrow();
    assert_eq!(p.items[0], old_item);
    assert_eq!(p.items[1]["tags"], json!([receipt["trialSeedTag"]]));
    assert_eq!((p.adds, p.replacements), (1, 0));
    assert_eq!(
        sha(&fs::read(old_item["filePath"].as_str().unwrap()).unwrap()),
        legacy
    );
}

#[test]
#[cfg(feature = "eagle-maintenance-trial")]
fn unbound_candidate_can_inspect_legacy_but_cannot_use_it_as_current() {
    let f = Fixture::new();
    let revision = f.add_legacy(None, &fixed_manifest("historical"));
    let mut historical = f.probe.borrow().items[0].clone();
    let mut note: Value = serde_json::from_str(historical["annotation"].as_str().unwrap()).unwrap();
    note["currentIndex"] = json!({"format":"resource-records-current-v1","libraryId":"fixture","itemId":"$self","revision":revision});
    historical["annotation"] = json!(note.to_string());
    historical["tags"]
        .as_array_mut()
        .unwrap()
        .push(json!("resource-records-current-v1"));
    f.probe.borrow_mut().items[0] = historical.clone();
    let mut eagle = f.reopen();
    assert!(eagle.current().err().unwrap().contains("INDEX_REQUIRED"));
    assert!(
        eagle
            .prepare(&registration(), Some(&f.source()))
            .err()
            .unwrap()
            .to_string()
            .contains("INDEX_REQUIRED")
    );
    assert!(f.probe.borrow().gets.is_empty());
    let inspected = eagle.initialize_current_index(false).unwrap();
    assert_eq!(inspected["status"], "existing");
    assert_eq!(inspected["revision"], revision);
    let p = f.probe.borrow();
    assert_eq!(p.items.as_slice(), &[historical]);
    assert_eq!((p.adds, p.replacements), (0, 0));
}

#[test]
fn fixed_writer_lock_is_shared_across_adapters_and_released_on_exit() {
    use super::fixture::ReplaceFixture;
    let f = Fixture::new();
    f.fixed(&fixed_manifest("initial"));
    f.probe.borrow_mut().replacement = Some(ReplaceFixture::SaveWithoutReceipt);
    let mut first = f.reopen_fixed();
    let mut second = f.reopen_fixed();
    let op = metadata("before", "after");
    first.prepare(&op, None).unwrap();
    assert!(
        second
            .prepare(&op, None)
            .err()
            .unwrap()
            .to_string()
            .contains("fixed writer lock")
    );
    assert_eq!(f.probe.borrow().replacements, 0);
    drop(first);
    second.prepare(&op, None).unwrap();
}

#[test]
#[cfg(feature = "eagle-maintenance-trial")]
fn plain_candidate_cannot_initialize_legacy_pointer_in_empty_library() {
    let f = Fixture::new();
    let eagle = f.reopen();
    assert_eq!(
        eagle.initialize_current_index(false).unwrap()["status"],
        "read-only"
    );
    assert!(
        eagle
            .initialize_current_index(true)
            .unwrap_err()
            .contains("legacy pointer publication is disabled")
    );
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (0, 0));
    assert!(p.items.is_empty());
}

#[test]
fn fixed_trial_wrong_id_cannot_publish_another_trials_seed() {
    use super::fixture::ReplaceFixture;
    let f = Fixture::new();
    let bootstrap = || {
        let mut trial = f.reopen();
        trial.fixed_trial = true;
        trial.initialize_current_index(true).unwrap()
    };
    let a = bootstrap();
    let b = bootstrap();
    assert_ne!(a["revision"], b["revision"]);
    assert_ne!(a["itemId"], b["itemId"]);
    let mut mistaken = f.reopen();
    mistaken.fixed_trial = true;
    mistaken.fixed_index_id = Some(b["itemId"].as_str().unwrap().into());
    mistaken.fixed_trial_seed = Some(a["trialSeedTag"].as_str().unwrap().into());
    f.probe.borrow_mut().replacement = Some(ReplaceFixture::SaveWithoutReceipt);
    let error = mistaken
        .prepare(&registration(), Some(&f.source()))
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("does not match the trial seed binding"),
        "{error}"
    );
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (2, 0));
}
