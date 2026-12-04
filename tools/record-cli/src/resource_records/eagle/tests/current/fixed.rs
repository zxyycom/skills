use super::*;

pub(super) fn fixed_manifest(title: &str) -> Value {
    json!({"schemaVersion":2,"libraryId":"fixture","resources":[{"id":"R","title":title,"tags":["before"]}],"relations":[],"currentByLineage":{},"idHighWater":0,"receipts":{},"cardPlans":{}})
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
