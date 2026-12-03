use super::*;

fn sdk_with(bytes: Vec<u8>) -> Sdk {
    Sdk::owned(
        RefCell::new(Target {
            bytes,
            ..Default::default()
        }),
        false,
    )
}

fn state_file(root: &Path, suffix: &str) -> PathBuf {
    fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            let name = p.file_name().unwrap().to_str().unwrap();
            name.starts_with(".resource-records-replica-") && name.ends_with(suffix)
        })
        .expect("synthetic target state")
}

#[test]
fn cold_restore_requires_exact_library_item_and_independent_seen_floor() {
    let f = Fixture::new();
    let mut remote = manifest(6, "remote", "", false);
    f.local.edit().unwrap().record_seen_high_water(7).unwrap();
    for (library, id, high, reason) in [
        ("another", ITEM, 9, "WRONG_LIBRARY"),
        ("demo", "OTHER", 9, "identity mismatch"),
        ("demo", ITEM, 6, "ID_HIGH_WATER_ROLLBACK"),
    ] {
        remote["libraryId"] = json!(library);
        remote["idHighWater"] = json!(high);
        let fixed = index::encode_fixed(Some(id), None, None, &remote);
        let error = restore_from(&f.local, &f.eagle(sdk_with(fixed)), f.journal(ITEM)).unwrap_err();
        assert!(error.contains(reason), "{error}");
        assert!(!f.main.exists() && f.journal(ITEM).confirmed().is_none());
    }
}

#[test]
fn restore_cannot_commit_main_without_durable_evidence_of_the_observed_target() {
    let f = Fixture::new();
    let journal = f.journal(ITEM);
    let receipt = state_file(f.root.path(), ".lock").with_extension("receipt.json");
    let fixed = index::encode_fixed(Some(ITEM), None, None, &manifest(8, "remote", "", false));
    let mut sdk = sdk_with(fixed);
    sdk.during_read = Some(Box::new(move || fs::create_dir(&receipt).unwrap()));
    let result = restore_from(&f.local, &f.eagle(sdk), journal);
    assert!(result.is_err() || !result.unwrap().succeeded());
    assert!(
        !f.main.exists(),
        "main became publishable without any confirmed receipt"
    );
}

#[test]
fn interrupted_successor_install_resumes_only_from_the_verified_old_bytes() {
    let f = Fixture::new();
    let old = index::encode_fixed(Some(ITEM), None, None, &manifest(2, "old", "", false));
    let restored =
        restore_from(&f.local, &f.eagle(sdk_with(old.clone())), f.journal(ITEM)).unwrap();
    assert!(restored.succeeded(), "{restored:?}");
    let before = fs::read(&f.main).unwrap();
    let new = index::encode_fixed(
        Some(ITEM),
        Some(&sha(&old)),
        None,
        &manifest(3, "latest", "", false),
    );
    let sdk = sdk_with(new);
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);

    // A saved edit after a completed restore is not an eligible restore baseline.
    f.seed(&manifest(2, "author after restore", "", false));
    let edited = fs::read(&f.main).unwrap();
    assert_ne!(edited, before);
    assert!(
        restore_from(&f.local, &eagle, f.journal(ITEM))
            .unwrap_err()
            .contains("unpublished")
    );
    assert_eq!(fs::read(&f.main).unwrap(), edited);
    fs::write(&f.main, &before).unwrap();

    // Materialize the on-disk state at process exit just before the atomic main commit.
    let observed = Observed::read(&f.local, &eagle, ITEM).unwrap();
    f.journal(ITEM)
        .begin_restore(observed.mark, Some(&sha(&before)))
        .unwrap();
    assert!(
        Sync {
            local: &f.local,
            eagle: &eagle,
            expected: None
        }
        .run(f.journal(ITEM))
        .unwrap_err()
        .contains("interrupted")
    );
    let mut author = fs::read(&f.main).unwrap();
    author.push(b' '); // Preserve even a change to the verified baseline's exact bytes.
    fs::write(&f.main, &author).unwrap();
    let edited = fs::read(&f.main).unwrap();
    assert!(
        restore_from(&f.local, &eagle, f.journal(ITEM))
            .unwrap_err()
            .contains("unpublished")
    );
    assert_eq!(fs::read(&f.main).unwrap(), edited);
    fs::write(&f.main, before).unwrap();
    assert!(
        restore_from(&f.local, &eagle, f.journal(ITEM))
            .unwrap()
            .succeeded()
    );
    assert_eq!(
        f.local.require().unwrap().manifest["resources"][0]["title"],
        "latest"
    );
    assert!(f.sync(&eagle, ITEM, None).succeeded() && target.borrow().writes.is_empty());
}

#[test]
fn display_uses_the_offered_snapshot_when_the_author_edits_during_replace() {
    let f = Fixture::new();
    let published = manifest(2, "published", "first", true);
    f.seed(&published);
    let mut sdk = sdk_with(vec![]);
    sdk.shared.borrow_mut().display = Some((
        f.library.clone(),
        json!({"id":"MEDIA-A","name":"manual","tags":[],"annotation":"old"}),
    ));
    let native = sdk.shared.clone();
    let local = LocalIndex::bind(&f.library, "demo", &f.main).unwrap();
    sdk.during_write = Some(Box::new(move || {
        local
            .edit()
            .unwrap()
            .write(&manifest(2, "concurrent", "next", false))
            .unwrap();
    }));
    let report = f.sync(&f.eagle(sdk), ITEM, None);
    assert!(report.succeeded(), "{report:?}");
    assert_eq!(
        native.borrow().display.as_ref().unwrap().1["annotation"],
        "first"
    );
    assert_eq!(
        f.local.require().unwrap().manifest["resources"][0]["title"],
        "concurrent"
    );
}

#[test]
fn stable_receipt_cannot_be_reassigned_to_another_exact_ref() {
    let f = Fixture::new();
    let mut first = manifest(1, "first", "", false);
    let mut second = first["resources"][0].clone();
    second["id"] = json!("B");
    second["lineageId"] = json!("B");
    first["resources"].as_array_mut().unwrap().push(second);
    first["currentByLineage"]["B"] = json!("B@v1");
    first["receipts"]["key"] = json!({"requestHash":"a".repeat(64),"planDigest":"b".repeat(64),"summary":{"ref":"A@v1"},"cardIds":[]});
    let mark = |manifest: &Value| {
        Mark::local(
            &f.local
                .decode(serde_json::to_vec(manifest).unwrap())
                .unwrap(),
        )
        .unwrap()
    };
    let confirmed = mark(&first);
    first["resources"][0]["versions"][0]["snapshot"]["title"] = json!("edited title");
    assert!(mark(&first).facts.extends(&confirmed.facts));
    first["receipts"]["key"]["summary"]["ref"] = json!("B@v1");
    assert!(!mark(&first).facts.extends(&confirmed.facts));
}

#[test]
fn unwritable_pending_evidence_prevents_invoking_replacement() {
    let f = Fixture::new();
    f.seed(&manifest(2, "next", "", false));
    let journal = f.journal(ITEM);
    let receipt = state_file(f.root.path(), ".lock").with_extension("receipt.json");
    fs::create_dir(receipt).unwrap();
    let sdk = sdk_with(b"unchanged remote".to_vec());
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);
    let prior = fs::read(&f.main).unwrap();
    let result = Sync {
        local: &f.local,
        eagle: &eagle,
        expected: None,
    }
    .run(journal);
    assert!(result.is_err() || !result.unwrap().succeeded());
    assert!(target.borrow().writes.is_empty());
    assert_eq!(target.borrow().bytes, b"unchanged remote");
    assert_eq!(fs::read(&f.main).unwrap(), prior);
}

use std::process::Command;
const CHILD: &str = "RR_SYNTHETIC_REPLICA_CRASH_CHILD";

fn crash_during_replace() -> ! {
    let root = std::env::current_dir().unwrap();
    let library = root.join("not-opened.library");
    let local = LocalIndex::bind(&library, "demo", &root.join("main.json")).unwrap();
    let mut sdk = sdk_with(vec![]);
    let target = sdk.shared.clone();
    let fixed = root.join("synthetic-remote.json");
    let journal = Journal::in_root(&local, ITEM, &root).unwrap();
    sdk.during_write = Some(Box::new(move || {
        let lock =
            super::super::super::local_index::lock_handle(&state_file(&root, ".lock")).unwrap();
        assert!(matches!(
            lock.try_lock(),
            Err(std::fs::TryLockError::WouldBlock)
        ));
        fs::write(&fixed, &target.borrow().bytes).unwrap();
        std::process::exit(17); // No destructor or reply from the SDK.
    }));
    let eagle = Eagle::build(&library, "demo", Box::new(sdk)).unwrap();
    Sync {
        local: &local,
        eagle: &eagle,
        expected: None,
    }
    .run(journal)
    .unwrap();
    panic!("child never reached the replace boundary");
}

#[test]
fn process_exit_after_replace_releases_target_lock_and_reconciles_without_another_write() {
    if std::env::var(CHILD).as_deref() == Ok("1") {
        crash_during_replace();
    }
    let f = Fixture::new();
    f.seed(&manifest(5, "candidate", "", false));
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", thread::current().name().unwrap(), "--nocapture"])
        .env(CHILD, "1")
        .current_dir(f.root.path())
        .output()
        .unwrap();
    assert_eq!(child.status.code(), Some(17), "{child:?}");
    let fixed = fs::read(f.root.path().join("synthetic-remote.json")).unwrap();
    let lock =
        super::super::super::local_index::lock_handle(&state_file(f.root.path(), ".lock")).unwrap();
    lock.try_lock()
        .expect("the exited process must release the OS lock");
    drop(lock);
    let sdk = sdk_with(fixed);
    let target = sdk.shared.clone();
    let report = f.sync(&f.eagle(sdk), ITEM, None);
    assert!(matches!(report.index, IndexStage::Reconciled { .. }));
    assert!(report.succeeded());
    assert_eq!(target.borrow().reads, [ITEM]);
    assert!(target.borrow().writes.is_empty() && f.journal(ITEM).pending().unwrap().is_none());
}
