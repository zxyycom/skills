//! Current-index discovery, binding, cache, and verified reads.

use super::*;

#[test]
fn ordinary_current_never_scans_legacy_history_and_initialization_promotes_in_place() {
    for history_len in [1, 12] {
        let f = Fixture::new();
        let mut tip = None;
        let manifest = json!({"schemaVersion":1,"libraryId":"fixture",
            "resources":[{"id":"R","title":"Current candidate","versions":[]}],"relations":[]});
        for _ in 0..history_len {
            tip = Some(f.add_legacy(tip.as_deref(), &manifest));
        }
        let eagle = f.reopen();
        assert!(eagle.current().err().unwrap().contains("INDEX_REQUIRED"));
        assert_eq!(f.probe.borrow().gets.len(), 1);
        assert_eq!(
            f.probe.borrow().gets[0]["tags"],
            json!(["resource-records-current-v1"])
        );
        assert_eq!(
            eagle.initialize_current_index(false).unwrap()["status"],
            "ready"
        );
        assert_eq!((f.probe.borrow().adds, f.probe.borrow().updates), (0, 0));
        assert_eq!(
            eagle.initialize_current_index(true).unwrap()["revision"],
            tip.unwrap()
        );
        assert_eq!((f.probe.borrow().adds, f.probe.borrow().updates), (0, 1));
        assert_eq!(
            eagle.initialize_current_index(true).unwrap()["status"],
            "existing"
        );
        assert_eq!(f.probe.borrow().updates, 1);
        // Initialization has established the authority; an old, non-current
        // object may be unreadable without making ordinary discovery fail.
        if history_len > 1 {
            let oldest = f.probe.borrow().items[0]["filePath"]
                .as_str()
                .unwrap()
                .to_owned();
            fs::write(oldest, b"no longer a readable ancestor").unwrap();
        }
        f.probe.borrow_mut().gets.clear();
        let found = show_probe(&f.reopen(), "current candidate").unwrap();
        assert_eq!(found["hits"][0]["ref"], "R");
        assert_eq!(found["hits"][0]["fields"], json!(["title"]));
        let p = f.probe.borrow();
        let current = json!([format!("LEGACY-{}", history_len - 1)]);
        let head = json!(["resource-records-current-v1"]);
        assert!(p.gets.len() <= 3, "{:?}", p.gets);
        assert!(p.gets.iter().any(|query| query["tags"] == head));
        assert!(p.gets.iter().any(|query| query["ids"] == current));
        assert!(
            p.gets.iter().all(|query| {
                (query["ids"] == current && query["tags"].is_null())
                    || (query["tags"] == head && query["ids"].is_null())
            }),
            "{:?}",
            p.gets
        );
        assert!(
            p.items.last().unwrap()["tags"]
                .as_array()
                .unwrap()
                .contains(&json!("preserved"))
        );
    }
}

#[test]
fn empty_library_can_be_bound_natively_but_preview_and_ambiguity_do_not_write() {
    let f = Fixture::new();
    let eagle = f.reopen();
    assert_eq!(
        eagle.initialize_current_index(false).unwrap()["status"],
        "ready"
    );
    assert!(!f.tmp.path().join("stable-cache").exists());
    let path = f.probe.borrow().path.join("foreign");
    f.probe
        .borrow_mut()
        .items
        .push(json!({"id":"FOREIGN","tags":[],"filePath":path}));
    assert!(
        eagle
            .initialize_current_index(true)
            .unwrap_err()
            .contains("INITIALIZATION_CONFLICT")
    );
    assert_eq!(f.probe.borrow().adds, 0);
    f.probe.borrow_mut().items.clear();
    let initial = eagle.initialize_current_index(true).unwrap();
    let next = f.reopen();
    assert_eq!(initial["status"], "initialized");
    assert_eq!(next.current().unwrap().revision, initial["revision"]);
    assert_eq!(
        next.initialize_current_index(true).unwrap()["status"],
        "existing"
    );
    assert_eq!(f.probe.borrow().adds, 1);
}

#[test]
fn empty_library_guard_refuses_second_import_after_ambiguous_receipt() {
    for applied in [false, true] {
        let f = Fixture::new();
        f.probe.borrow_mut().fail_before_add = !applied;
        f.probe.borrow_mut().fail_add_receipt = applied;
        assert!(
            f.reopen()
                .initialize_current_index(true)
                .unwrap_err()
                .contains("WRITE_OUTCOME_UNKNOWN")
        );
        let next = f.reopen().initialize_current_index(true);
        if applied {
            assert_eq!(next.unwrap()["status"], "existing");
        } else {
            assert!(next.unwrap_err().contains("INITIALIZATION_OUTCOME_UNKNOWN"));
        }
        assert_eq!(f.probe.borrow().adds, 1);
    }
}

#[test]
fn reopens_verified_cache_and_replaces_it_only_after_new_head_verification() {
    let f = Fixture::new();
    let mut eagle = f.reopen();
    eagle.initialize_current_index(true).unwrap();
    let old = eagle.current().unwrap();
    let cache = f.cache_file();
    let before = fs::read(&cache).unwrap();
    assert_eq!(sha(&before), old.revision);
    let op = registration();
    let plan = eagle.prepare(&op, Some(&f.source())).unwrap();
    eagle.commit(&op, &plan).unwrap();
    let mut next = f.reopen();
    let after = next.current().unwrap();
    assert_eq!(cache, f.cache_file());
    assert_ne!(before, fs::read(&cache).unwrap());
    assert_eq!(sha(&fs::read(&cache).unwrap()), after.revision);
    let file = after.records[0].versions[0].file.as_ref().unwrap();
    assert_eq!(file.filename.as_deref(), Some("unique-file-name.png"));
    let mut copy = Vec::new();
    next.open_object(&after, file)
        .unwrap()
        .read_to_end(&mut copy)
        .unwrap();
    assert_eq!(copy, b"exact source bytes");
    assert_eq!(next.read_back(&op, &plan).status, ItemStatus::Applied);
    let latest = f.probe.borrow().items.last().unwrap()["filePath"]
        .as_str()
        .unwrap()
        .to_owned();
    fs::write(latest, b"corrupt current index").unwrap();
    assert!(
        f.reopen()
            .current()
            .err()
            .unwrap()
            .contains("FINGERPRINT_MISMATCH")
    );
    assert_eq!(sha(&fs::read(cache).unwrap()), after.revision);
}

#[test]
fn original_must_stay_inside_bound_library_and_match_expected_bytes() {
    let f = Fixture::new();
    let mut eagle = f.reopen();
    eagle.initialize_current_index(true).unwrap();
    let op = registration();
    let source = f.source();
    let plan = eagle.prepare(&op, Some(&source)).unwrap();
    eagle.commit(&op, &plan).unwrap();
    let snap = eagle.current().unwrap();
    let file = snap.records[0].versions[0].file.as_ref().unwrap();
    let mut p = f.probe.borrow_mut();
    let item = p.items.iter_mut().find(|i| i["id"] == "CREATED-2").unwrap();
    fs::write(item["filePath"].as_str().unwrap(), b"tampered").unwrap();
    drop(p);
    // Fetch receives an unread stream and verifies the copied bytes before
    // publishing. Registration readback must still verify the original itself.
    let mut bytes = Vec::new();
    eagle
        .open_object(&snap, file)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    assert_eq!(bytes, b"tampered");
    assert!(
        eagle
            .verified_object(&file.locator, &file.sha256)
            .unwrap_err()
            .contains("FINGERPRINT_MISMATCH")
    );
    f.probe.borrow_mut().items[1]["filePath"] = json!(source.path);
    assert!(
        eagle
            .open_object(&snap, file)
            .err()
            .unwrap()
            .contains("outside bound library")
    );
}

#[test]
fn rejects_switched_library_and_wrong_manifest_identity_before_any_write() {
    let f = Fixture::new();
    let eagle = f.reopen();
    let library = f.probe.borrow().path.clone();
    let other = f.tmp.path().join("other.library");
    fs::create_dir(&other).unwrap();
    f.probe.borrow_mut().path = other;
    assert!(
        eagle
            .initialize_current_index(true)
            .unwrap_err()
            .contains("WRONG_LIBRARY")
    );
    f.probe.borrow_mut().path = library.clone();
    eagle.initialize_current_index(true).unwrap();
    let wrong = f.open_with_id("different-id");
    assert!(
        wrong
            .initialize_current_index(true)
            .unwrap_err()
            .contains("WRONG_LIBRARY")
    );
    assert_eq!(f.probe.borrow().adds, 1);
    assert_eq!(f.probe.borrow().updates, 0);
}

mod fixed;
