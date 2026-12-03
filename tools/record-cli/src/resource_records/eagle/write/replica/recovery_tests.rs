use super::*;

#[test]
fn restore_accepts_eagle_only_snapshot_with_oversize_body_but_blocks_unpublished_edits() {
    let f = Fixture::new();
    let body = format!("#\n{}", "💡".repeat(999));
    let mut snapshot = manifest(4, "remote", &body, true);
    for (id, parent, text) in [
        ("v2", "A@v1", format!("{body}!")),
        ("v3", "A@v2", "current".into()),
    ] {
        snapshot["resources"][0]["versions"].as_array_mut().unwrap().push(json!({
            "id":id,"parent":parent,"snapshot":{"title":"remote","tags":[],"collections":[],"uses":[],"body":text}}));
    }
    snapshot["currentByLineage"]["A"] = json!("A@v3");
    let first = index::encode_fixed(Some(ITEM), None, None, &snapshot);
    let sdk = Sdk::owned(
        RefCell::new(Target {
            bytes: first.clone(),
            display: Some((
                f.library.clone(),
                json!({"id":"MEDIA-A","name":"manual","tags":[],"annotation":"manual"}),
            )),
            ..Default::default()
        }),
        false,
    );
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);
    let report = restore_from(&f.local, &eagle, f.journal(ITEM)).unwrap();
    assert!(report.succeeded());
    let second = json!({"ref":"A@v2","length":1002,"limit":1000});
    let both = json!([{"ref":"A@v1","length":1001,"limit":1000},second]);
    assert_eq!(json!(report.body_violations), both);
    assert_eq!(f.local.require().unwrap().manifest, snapshot);
    let blocked = |expected: Value| {
        let report = f.sync(&eagle, ITEM, None);
        assert!(!report.succeeded());
        assert_eq!(json!(report.body_violations), expected);
        assert!(matches!(report.index, IndexStage::NotAttempted));
        assert!(matches!(report.display, DisplayStage::NotAttempted));
        let target = target.borrow();
        assert!(target.writes.is_empty() && target.display_calls.is_empty());
        assert_eq!(target.bytes, first);
    };
    blocked(both);
    let repaired = format!("#\n{}", "💡".repeat(998));
    snapshot["resources"][0]["versions"][0]["snapshot"]["body"] = json!(repaired);
    f.seed(&snapshot);
    blocked(json!([second]));
    // Restore cannot erase the author's first, still-unpublished repair.
    let before = fs::read(&f.main).unwrap();
    assert!(
        restore_from(&f.local, &eagle, f.journal(ITEM))
            .unwrap_err()
            .contains("unpublished")
    );
    assert_eq!(fs::read(&f.main).unwrap(), before);
    snapshot["resources"][0]["versions"][1]["snapshot"]["body"] = json!("repaired history");
    f.seed(&snapshot);
    let report = f.sync(&eagle, ITEM, None);
    assert!(report.succeeded(), "{report:?}");
    assert!(matches!(report.index, IndexStage::Published { .. }));
    assert_eq!(
        json!(report.display),
        json!({"status":"complete","items":[{"itemId":"MEDIA-A","status":"succeeded","nameTags":"verified"}]})
    );
    let target = target.borrow();
    assert_eq!(target.writes, [ITEM]);
    assert_eq!(
        serde_json::from_slice::<Value>(&target.bytes).unwrap()["payload"]["manifest"],
        snapshot
    );
    assert_eq!(target.display.as_ref().unwrap().1["annotation"], repaired);
    assert!(!f.library.exists() && !f.root.path().join(".git").exists());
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
