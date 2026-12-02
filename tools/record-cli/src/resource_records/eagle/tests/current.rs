//! Current-index discovery, binding, cache, and verified reads.

use super::*;

#[test]
#[cfg(feature = "eagle-maintenance-trial")]
fn maintenance_resolves_an_unpointed_history_without_publishing_it() {
    let f = Fixture::new();
    let manifest = json!({"schemaVersion":1,"libraryId":"fixture","resources":[],"relations":[]});
    let earlier = f.add_legacy(None, &manifest);
    let latest = f.add_legacy(Some(&earlier), &manifest);
    f.probe.borrow_mut().items.reverse();
    let before = f.probe.borrow().items.clone();
    let eagle = f.reopen();
    let result = eagle.initialize_current_index(false).unwrap();
    assert_eq!(result["status"], "read-only");
    assert_eq!(result["revision"], latest);
    assert!(
        eagle
            .initialize_current_index(true)
            .unwrap_err()
            .contains("UNSUPPORTED")
    );
    assert_eq!(f.probe.borrow().items, before);
    assert!(!f.tmp.path().join("stable-cache").exists());
}

#[test]
fn reopens_verified_cache_and_replaces_it_only_after_new_head_verification() {
    let f = Fixture::writable_fixed(json!([]));
    let mut eagle = f.reopen_fixed();
    let old = eagle.current().unwrap();
    let cache = f.cache_file();
    let before = fs::read(&cache).unwrap();
    assert_eq!(sha(&before), old.revision);
    let op = registration();
    let plan = eagle.prepare(&op, Some(&f.source())).unwrap();
    eagle.commit(&op, &plan).unwrap();
    let after = f.reopen_fixed().current().unwrap();
    assert_eq!(cache, f.cache_file());
    assert_ne!(before, fs::read(&cache).unwrap());
    assert_eq!(sha(&fs::read(&cache).unwrap()), after.revision);
    let fixed = f.probe.borrow().path.join("index.json");
    fs::write(fixed, b"corrupt current index").unwrap();
    assert!(
        f.reopen_fixed()
            .current()
            .err()
            .unwrap()
            .contains("INVALID_INDEX")
    );
    assert_eq!(sha(&fs::read(cache).unwrap()), after.revision);
}

#[test]
fn original_must_stay_inside_bound_library_and_match_expected_bytes() {
    let f = Fixture::writable_fixed(json!([]));
    let mut eagle = f.reopen_fixed();
    let op = registration();
    let source = f.source();
    let plan = eagle.prepare(&op, Some(&source)).unwrap();
    eagle.commit(&op, &plan).unwrap();
    let snap = eagle.current().unwrap();
    let file = snap.records[0].versions[0].file.as_ref().unwrap();
    let p = f.probe.borrow();
    let item = p
        .items
        .iter()
        .position(|i| i["id"] == file.locator)
        .unwrap();
    fs::write(p.items[item]["filePath"].as_str().unwrap(), b"tampered").unwrap();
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
    f.probe.borrow_mut().items[item]["filePath"] = json!(source.path);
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
    let f = Fixture::writable_fixed(json!([]));
    let eagle = f.reopen_fixed();
    let library = f.probe.borrow().path.clone();
    let other = f.tmp.path().join("other.library");
    fs::create_dir(&other).unwrap();
    f.probe.borrow_mut().path = other;
    assert!(eagle.current().err().unwrap().contains("WRONG_LIBRARY"));
    f.probe.borrow_mut().path = library;
    let mut wrong = f.open_with_id("different-id");
    wrong.fixed_index_id = Some("FIXED".into());
    assert!(wrong.current().err().unwrap().contains("WRONG_LIBRARY"));
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (0, 0));
}

mod fixed;
