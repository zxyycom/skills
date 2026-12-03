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
    let at_limit = format!("#\n{}", "💡".repeat(998));
    let excess = format!("{at_limit}界");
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
    let blocked = |expected: Value| {
        let report = f.sync(&eagle, ITEM, None);
        assert!(!report.succeeded());
        assert_eq!(json!(report.body_violations), expected);
        assert!(matches!(report.index, IndexStage::NotAttempted));
        assert!(matches!(report.display, DisplayStage::NotAttempted));
        let target = target.borrow();
        assert!(target.writes.is_empty() && target.display_calls.is_empty());
    };
    let oversized = with_card(&excess, &longer);
    f.seed(&oversized);
    blocked(violations());

    // Restoring legacy content confirms the unchanged snapshot, so sync would only display it.
    let fixed = index::encode_fixed(Some(ITEM), None, None, &oversized);
    let fixed_sha = sha(&fixed);
    target.borrow_mut().bytes = fixed;
    let restored = restore_from(&f.local, &eagle, f.journal(ITEM)).unwrap();
    assert!(restored.succeeded(), "{restored:?}");
    let journal = f.journal(ITEM);
    let confirmed = journal.confirmed().unwrap();
    assert_eq!(confirmed.target_sha256, fixed_sha);
    assert_eq!(
        confirmed.local_revision,
        f.local.require().unwrap().projection.revision
    );
    drop(journal);
    blocked(violations());

    f.seed(&with_card(&at_limit, &longer));
    blocked(json!([violations()[1]]));
    let snapshot = with_card(&at_limit, "repaired history");
    f.seed(&snapshot);
    let report = f.sync(&eagle, ITEM, None);
    assert!(matches!(report.index, IndexStage::Published { .. }));
    let target = target.borrow();
    assert_eq!(target.writes, [ITEM]);
    assert_eq!(
        serde_json::from_slice::<Value>(&target.bytes).unwrap()["payload"]["manifest"],
        snapshot
    );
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
    let (reader, writer) = mpsc::sync_channel(0);
    let (done, committed) = mpsc::sync_channel(0);
    let library = f.library.clone();
    let main = f.main.clone();
    let concurrent = thread::spawn(move || {
        writer.recv_timeout(Duration::from_secs(5)).unwrap();
        LocalIndex::bind(&library, "demo", &main)
            .unwrap()
            .edit()
            .unwrap()
            .write(&manifest(5, "author", "", false))
            .unwrap();
        done.send(()).unwrap();
    });
    let with_hook = Eagle::build(
        &f.library,
        "demo",
        Box::new(Sdk {
            shared: target.clone(),
            library_name: "not-opened.library",
            lose_reply: false,
            during_read: Some(Box::new(move || {
                reader.send(()).unwrap();
                committed.recv_timeout(Duration::from_secs(5)).unwrap();
            })),
            during_write: None,
        }),
    )
    .unwrap();
    assert!(
        restore_from(&f.local, &with_hook, f.journal(ITEM))
            .unwrap_err()
            .contains("changed during")
    );
    concurrent.join().unwrap();
    assert_eq!(
        f.local.require().unwrap().manifest["resources"][0]["title"],
        "author"
    );
}
