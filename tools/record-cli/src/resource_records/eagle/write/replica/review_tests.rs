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

    // Distinct paths under the original service's lexical identity contract,
    // even on Windows where both directory names lowercase to the same string.
    let bind = |name| LocalIndex::bind(&f.root.path().join(name), "demo", &f.main).unwrap();
    let a = bind("K.library");
    let b = bind("K.library");
    let mut mark = Mark::local(
        &a.decode(serde_json::to_vec(&manifest(7, "A", "", false)).unwrap())
            .unwrap(),
    )
    .unwrap();
    mark.target_sha256 = "a".repeat(64);
    Journal::in_root(&a, ITEM, f.root.path())
        .unwrap()
        .confirm(mark)
        .unwrap();
    assert!(
        Journal::in_root(&b, ITEM, f.root.path())
            .unwrap()
            .confirmed()
            .is_none()
    );
}

struct NoReplacement;
impl Transport for NoReplacement {
    fn call(&self, _: Tool, _: Value) -> Result<Value, CallError> {
        Err(CallError::NotSent("fixture: card unavailable".into()))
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
    restore_from(&f.local, &f.eagle(sdk_with(old.clone())), f.journal(ITEM)).unwrap();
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
    f.seed(&manifest(3, "author", "", false));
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
fn display_uses_the_offered_snapshot_and_does_not_require_a_replacement_for_retry() {
    let f = Fixture::new();
    let published = manifest(2, "published", "first", true);
    f.seed(&published);
    let mut sdk = sdk_with(vec![]);
    let local = LocalIndex::bind(&f.library, "demo", &f.main).unwrap();
    sdk.during_write = Some(Box::new(move || {
        local
            .edit()
            .unwrap()
            .write(&manifest(2, "concurrent", "next", false))
            .unwrap();
    }));
    let first = serde_json::to_value(f.sync(&f.eagle(sdk), ITEM, None)).unwrap();
    assert_eq!(first["index"]["status"], "published");
    assert_eq!(first["display"]["items"][0]["itemId"], "MEDIA-A");
    f.seed(&published);
    let eagle = Eagle::build(&f.library, "demo", Box::new(NoReplacement)).unwrap();
    let retry = serde_json::to_value(f.sync(&eagle, ITEM, None)).unwrap();
    assert_eq!(retry["index"]["status"], "unchanged");
    assert_eq!(retry["display"]["items"][0]["itemId"], "MEDIA-A");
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
    let sdk = sdk_with(vec![]);
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);
    f.seed(&first);
    assert!(f.sync(&eagle, ITEM, None).succeeded());
    first["receipts"]["key"]["summary"]["ref"] = json!("B@v1");
    f.seed(&first);
    let result = Sync {
        local: &f.local,
        eagle: &eagle,
        expected: None,
    }
    .run(f.journal(ITEM));
    assert!(result.unwrap_err().contains("INDEX_FORK"));
    assert_eq!(target.borrow().writes, [ITEM]);
}

#[test]
fn full_journal_stops_publication_and_restore_before_committing_any_bytes() {
    let f = Fixture::new();
    let old = index::encode_fixed(Some(ITEM), None, None, &manifest(1, "old", "", false));
    restore_from(&f.local, &f.eagle(sdk_with(old.clone())), f.journal(ITEM)).unwrap();
    let receipt = state_file(f.root.path(), ".receipt.json");
    let mut state: Value = serde_json::from_slice(&fs::read(&receipt).unwrap()).unwrap();
    let row = json!({"targetSha256":"a".repeat(64), "manifestSha256":"b".repeat(64)});
    const LIMIT: usize = 4 * 1024 * 1024;
    let count = (LIMIT - state.to_string().len() + 1) / (row.to_string().len() + 1);
    state["history"] = Value::Array(vec![row; count]);
    let nearly_full = serde_json::to_vec(&state).unwrap();
    assert!(nearly_full.len() <= LIMIT);
    fs::write(&receipt, &nearly_full).unwrap();
    let next = manifest(2, "next", "", false);
    let remote = index::encode_fixed(Some(ITEM), Some(&sha(&old)), None, &next);
    let sdk = sdk_with(remote);
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);
    let prior = fs::read(&f.main).unwrap();
    let saved_seen = fs::read(f.local.sidecar("seen.json")).unwrap();
    let failure = restore_from(&f.local, &eagle, f.journal(ITEM)).unwrap_err();
    assert!(failure.contains("limit 4194304 bytes"), "{failure}");
    assert_eq!(fs::read(&f.main).unwrap(), prior);
    assert_eq!(fs::read(f.local.sidecar("seen.json")).unwrap(), saved_seen);
    f.seed(&next);
    let failure = Sync {
        local: &f.local,
        eagle: &eagle,
        expected: None,
    }
    .run(f.journal(ITEM))
    .unwrap_err();
    assert!(failure.contains("limit 4194304 bytes"), "{failure}");
    assert!(target.borrow().writes.is_empty());
    assert_eq!(fs::read(&receipt).unwrap(), nearly_full);
    assert!(!fs::read_dir(f.root.path()).unwrap().any(|entry| {
        entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains(".candidate-")
    }));
}

use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
};
const CHILD: &str = "RR_SYNTHETIC_REPLICA_CRASH_CHILD";

fn crash_during_replace() -> ! {
    let root = std::env::current_dir().unwrap();
    let library = root.join("not-opened.library");
    let local = LocalIndex::bind(&library, "demo", &root.join("main.json")).unwrap();
    let mut sdk = sdk_with(vec![]);
    let target = sdk.shared.clone();
    let fixed = root.join("synthetic-remote.json");
    sdk.during_write = Some(Box::new(move || {
        fs::write(&fixed, &target.borrow().bytes).unwrap();
        println!("REPLICA_HELD");
        std::io::stdout().flush().unwrap();
        std::io::stdin().read_exact(&mut [0]).unwrap();
        std::process::exit(17); // No destructor or reply from the SDK.
    }));
    let eagle = Eagle::build(&library, "demo", Box::new(sdk)).unwrap();
    Sync {
        local: &local,
        eagle: &eagle,
        expected: None,
    }
    .run(Journal::in_root(&local, ITEM, &root).unwrap())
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
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", thread::current().name().unwrap(), "--nocapture"])
        .env(CHILD, "1")
        .current_dir(f.root.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    let monitor = thread::spawn(move || {
        let held = BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .any(|line| line == "REPLICA_HELD");
        let _ = tx.send(held);
    });
    assert!(rx.recv_timeout(Duration::from_secs(10)).unwrap());
    monitor.join().unwrap();
    let lock =
        super::super::super::local_index::lock_handle(&state_file(f.root.path(), ".lock")).unwrap();
    assert!(matches!(
        lock.try_lock(),
        Err(std::fs::TryLockError::WouldBlock)
    ));
    assert!(f.journal("OTHER").pending().unwrap().is_none());
    child.stdin.take().unwrap().write_all(b"x").unwrap();
    assert_eq!(child.wait().unwrap().code(), Some(17));
    let fixed = fs::read(f.root.path().join("synthetic-remote.json")).unwrap();
    assert_eq!(
        f.journal(ITEM).pending().unwrap().unwrap().target_sha256,
        sha(&fixed)
    );
    let sdk = sdk_with(fixed);
    let target = sdk.shared.clone();
    let report = f.sync(&f.eagle(sdk), ITEM, None);
    assert!(matches!(report.index, IndexStage::Reconciled { .. }));
    assert!(report.succeeded());
    assert_eq!(target.borrow().reads, [ITEM]);
    assert!(target.borrow().writes.is_empty() && f.journal(ITEM).pending().unwrap().is_none());
}
