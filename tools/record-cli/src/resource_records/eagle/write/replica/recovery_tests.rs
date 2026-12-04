use super::*;

#[test]
fn cold_restore_preserves_and_reports_oversize_historical_bodies() {
    let f = Fixture::new();
    let body = format!("#\n{}", "💡".repeat(999));
    let snapshot = historical_snapshot(&body, &format!("{body}!"));
    let fixed = index::encode_fixed(Some(ITEM), None, None, &snapshot);
    let sdk = Sdk::owned(
        RefCell::new(Target {
            bytes: fixed.clone(),
            ..Default::default()
        }),
        false,
    );
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);
    let report = restore_from(&f.local, &eagle, f.journal(ITEM)).unwrap();
    assert!(report.succeeded());
    assert!(matches!(report.local, LocalStage::Saved { .. }));
    assert_eq!(json!(report.body_violations), violations());
    assert_eq!(f.local.require().unwrap().manifest, snapshot);
    let target = target.borrow();
    assert_eq!(target.reads, [ITEM]);
    assert!(target.writes.is_empty() && target.display_calls.is_empty());
    assert_eq!(target.bytes, fixed);
    assert!(!f.library.exists() && !f.root.path().join(".git").exists());
}

fn historical_snapshot(first: &str, second: &str) -> Value {
    let mut snapshot = manifest(4, "remote", first, false);
    for (id, parent, text) in [("v2", "A@v1", second), ("v3", "A@v2", "current")] {
        snapshot["resources"][0]["versions"].as_array_mut().unwrap().push(json!({
            "id":id,"parent":parent,"snapshot":{"title":"remote","tags":[],"collections":[],"uses":[],"body":text}}));
    }
    snapshot["currentByLineage"]["A"] = json!("A@v3");
    snapshot
}

fn violations() -> Value {
    json!([{"ref":"A@v1","length":1001,"limit":1000},{"ref":"A@v2","length":1002,"limit":1000}])
}

#[test]
fn sync_checks_every_historical_body_before_replacing_or_displaying() {
    let f = Fixture::new();
    let excess = format!("#\n{}", "💡".repeat(999));
    let longer = format!("{excess}!");
    let sdk = Sdk::owned(Default::default(), false);
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);
    // Bind a card so an incorrectly attempted display is observable at the transport seam.
    let with_card = |first, second| {
        let mut snapshot = historical_snapshot(first, second);
        snapshot["resources"][0]["versions"][0]["file"] =
            manifest(4, "remote", first, true)["resources"][0]["versions"][0]["file"].clone();
        snapshot
    };
    let oversized = with_card(&excess, &longer);
    f.seed(&oversized);
    let report = f.sync(&eagle, ITEM, None);
    assert!(!report.succeeded());
    assert_eq!(json!(report.body_violations), violations());
    assert!(matches!(report.index, IndexStage::NotAttempted));
    assert!(matches!(report.display, DisplayStage::NotAttempted));
    assert!(target.borrow().writes.is_empty() && target.borrow().display_calls.is_empty());

    // Restored legacy content remains readable when the explicit display path refuses its body.
    let fixed = index::encode_fixed(Some(ITEM), None, None, &oversized);
    target.borrow_mut().bytes = fixed;
    let restored = restore_from(&f.local, &eagle, f.journal(ITEM)).unwrap();
    assert!(restored.succeeded(), "{restored:?}");
    assert!(f.confirm(&eagle, false).succeeded());
    let display = f.confirm(&eagle, true);
    assert!(!display.succeeded());
    assert_eq!(json!(display.body_violations), violations());
    assert!(target.borrow().display_calls.is_empty());
}

#[test]
fn restore_revalidates_local_after_read_and_rejects_known_rollback_or_fork() {
    let f = Fixture::new();
    let mut first = manifest(4, "first", "", false);
    let mut fixed = index::encode_fixed(Some(ITEM), None, None, &first);
    let sdk = Sdk::owned(
        RefCell::new(Target {
            bytes: fixed.clone(),
            ..Default::default()
        }),
        false,
    );
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);
    restore_from(&f.local, &eagle, f.journal(ITEM)).unwrap();
    first["idHighWater"] = json!(3);
    target.borrow_mut().bytes = index::encode_fixed(Some(ITEM), Some(&sha(&fixed)), None, &first);
    assert!(
        restore_from(&f.local, &eagle, f.journal(ITEM))
            .unwrap_err()
            .contains("ID_HIGH_WATER_ROLLBACK")
    );
    target.borrow_mut().bytes = index::encode_fixed(
        Some(ITEM),
        Some(&"a".repeat(64)),
        None,
        &manifest(5, "fork", "", false),
    );
    assert!(
        restore_from(&f.local, &eagle, f.journal(ITEM))
            .unwrap_err()
            .contains("INDEX_FORK")
    );
    fixed = index::encode_fixed(
        Some(ITEM),
        Some(&sha(&fixed)),
        None,
        &manifest(5, "valid", "", false),
    );
    target.borrow_mut().bytes = fixed;
    let local = LocalIndex::bind(&f.library, "demo", &f.main).unwrap();
    let with_hook = f.eagle(Sdk {
        shared: target,
        during_read: Some(Box::new(move || {
            local
                .edit()
                .unwrap()
                .write(&manifest(5, "author", "", false))
                .unwrap();
        })),
        ..Sdk::owned(Default::default(), false)
    });
    assert!(
        restore_from(&f.local, &with_hook, f.journal(ITEM))
            .unwrap_err()
            .contains("changed during")
    );
    assert_eq!(
        f.local.require().unwrap().manifest["resources"][0]["title"],
        "author"
    );
}
