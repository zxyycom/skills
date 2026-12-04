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
    let f = Fixture::new();
    let fixed = f.fixed(&fixed::fixed_manifest("previous"));
    let previous = fs::read(&fixed).unwrap();
    f.reopen_fixed().current().unwrap();
    let cache = f.cache_file();
    assert_eq!(fs::read(&cache).unwrap(), previous);
    let next = fixture::fixed_document(&fixed::fixed_manifest("next"));
    fs::write(fixed, &next).unwrap();
    let reader = f.reopen_fixed();
    let after = reader.current().unwrap();
    assert_eq!(cache, f.cache_file());
    assert_eq!(fs::read(cache).unwrap(), next.as_bytes());
    assert_eq!(after.revision, sha(next.as_bytes()));
    assert_eq!(
        reader.detail(&after, "R").unwrap()["resource"]["title"],
        "next"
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
