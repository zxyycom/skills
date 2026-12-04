use super::*;
use crate::resource_records::eagle::http::{CallError, Original, Tool, Transport};
use serde_json::{Value, json};
use std::{cell::RefCell, fs, path::PathBuf, rc::Rc, sync::mpsc, thread, time::Duration};

#[path = "review_tests.rs"]
mod review;

#[path = "test_fixture.rs"]
mod fixture;
use fixture::*;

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
fn failed_display_retry_does_not_replace_or_read_the_confirmed_index() {
    let f = Fixture::new();
    let revision = f.seed(&manifest(1, "published", "text", true));
    let sdk = Sdk::owned(Default::default(), false);
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);
    let report = f.sync(&eagle, ITEM, None);
    assert!(matches!(report.index, IndexStage::Published { .. }));
    assert!(matches!(report.display, DisplayStage::Incomplete { .. }));
    target.borrow_mut().display = Some((
        f.library.clone(),
        json!({"id":"MEDIA-A","name":"manual","tags":[],"annotation":"old"}),
    ));
    target.borrow_mut().replacement_unavailable = true;
    let unrelated_guard = sha(b"not the current target");
    let report = f.sync(&eagle, ITEM, Some(&unrelated_guard));
    assert!(matches!(report.index, IndexStage::Unchanged { .. }));
    assert!(report.succeeded(), "{report:?}");
    assert_eq!(
        target.borrow().display.as_ref().unwrap().1["annotation"],
        "text"
    );
    assert_eq!(
        target.borrow().guard,
        None,
        "display retry attempted replacement"
    );
    assert!(target.borrow().reads.is_empty());
    assert_eq!(target.borrow().writes, [ITEM]);
    assert_eq!(f.local.require().unwrap().projection.revision, revision);
}

#[test]
fn unknown_remains_durable_and_scoped_until_same_item_reads_candidate_bytes() {
    let f = Fixture::with_library_name("K.library");
    f.seed(&manifest(1, "candidate", "", false));
    let sdk = Sdk {
        library_name: "K.library",
        ..Sdk::owned(Default::default(), true)
    };
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);
    assert!(matches!(
        f.sync(&eagle, ITEM, None).index,
        IndexStage::Unknown { .. }
    ));
    let candidate_bytes = target.borrow().bytes.clone();
    let digest = sha(&candidate_bytes);
    let candidate = f.journal(ITEM).candidate(&digest);
    let receipt = state_file(f.root.path(), ".receipt.json");
    let pending = fs::read(&receipt).unwrap();
    assert_eq!(fs::read(&candidate).unwrap(), candidate_bytes);
    let undecodable_bytes = b"not JSON: synthetic third readback";
    target.borrow_mut().bytes = undecodable_bytes.to_vec();
    f.seed(&manifest(3, "next local", "", false));
    let alias =
        LocalIndex::bind(&f.library, "demo", &f.root.path().join("unrelated.json")).unwrap();
    let alias_journal = Journal::in_root(&alias, ITEM, f.root.path()).unwrap();
    let report = Sync {
        local: &alias,
        eagle: &eagle,
        expected: None,
    }
    .run(alias_journal)
    .unwrap();
    assert!(
        matches!(report.index, IndexStage::Unknown { candidate_sha256, detail }
        if candidate_sha256 == sha(&candidate_bytes) && detail.contains(&sha(undecodable_bytes)))
    );
    assert!(matches!(report.display, DisplayStage::NotAttempted));
    assert_eq!(fs::read(&candidate).unwrap(), candidate_bytes);
    assert_eq!(fs::read(receipt).unwrap(), pending);
    assert!(f.journal("FIXED-B").pending().unwrap().is_none());
    let different_library =
        LocalIndex::bind(&f.library.with_file_name("K.library"), "demo", &f.main).unwrap();
    assert!(
        Journal::in_root(&different_library, ITEM, f.root.path())
            .unwrap()
            .pending()
            .unwrap()
            .is_none()
    );
    assert_eq!(target.borrow().writes, [ITEM]);
    assert_eq!(target.borrow().reads, [ITEM]);
    target.borrow_mut().bytes = candidate_bytes;
    let report = restore_from(
        &alias,
        &eagle,
        Journal::in_root(&alias, ITEM, f.root.path()).unwrap(),
    )
    .unwrap();
    assert!(matches!(report.local, LocalStage::Saved { .. }));
    assert_eq!(
        alias.require().unwrap().manifest["resources"][0]["title"],
        "candidate"
    );
    assert_eq!(target.borrow().writes, [ITEM]);
    assert_eq!(target.borrow().reads, [ITEM, ITEM]);
    assert!(f.journal(ITEM).pending().unwrap().is_none());
    assert!(!candidate.exists());
}

#[test]
fn digest_guard_is_the_supplied_fixed_file_value_and_a_rejection_is_not_unknown() {
    let f = Fixture::new();
    let revision = f.seed(&manifest(2, "local", "", false));
    let expected = sha(b"previously verified fixed bytes");
    let sdk = Sdk::owned(
        RefCell::new(Target {
            replacement_unavailable: true,
            ..Default::default()
        }),
        false,
    );
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);
    assert_ne!(expected, revision);
    let report = f.sync(&eagle, ITEM, Some(&expected));
    assert!(matches!(report.index, IndexStage::NotInvoked { .. }));
    assert!(f.journal(ITEM).pending().unwrap().is_none());
    assert_eq!(target.borrow().guard.as_deref(), Some(expected.as_str()));
    assert!(target.borrow().reads.is_empty() && target.borrow().writes.is_empty());
}

#[path = "recovery_tests.rs"]
mod recovery;

fn waiting_publisher(
    f: &Fixture,
    waiting: mpsc::SyncSender<()>,
    finished: mpsc::SyncSender<(Report, Vec<u8>)>,
) -> thread::JoinHandle<()> {
    let library = f.library.clone();
    let main = f.main.clone();
    let root = f.root.path().to_owned();
    thread::spawn(move || {
        let local = LocalIndex::bind(&library, "demo", &main).unwrap();
        waiting.send(()).unwrap();
        let journal = Journal::in_root(&local, ITEM, &root).unwrap();
        let sdk = Sdk::owned(Default::default(), false);
        let target = sdk.shared.clone();
        let eagle = Eagle::build(&library, "demo", Box::new(sdk)).unwrap();
        let report = Sync {
            local: &local,
            eagle: &eagle,
            expected: None,
        }
        .run(journal)
        .unwrap();
        finished
            .send((report, target.borrow().bytes.clone()))
            .unwrap();
    })
}

#[test]
fn slow_sync_releases_edit_lock_and_waiting_sync_snapshots_the_latest_main() {
    let f = Fixture::new();
    let first_revision = f.seed(&manifest(4, "first", "", false));
    let held = f.journal(ITEM);
    let (waiting, started) = mpsc::sync_channel(1);
    let (finished, published) = mpsc::sync_channel(1);
    let published = Rc::new(published);
    let (editing, edit_now) = mpsc::sync_channel(0);
    let (edited, committed) = mpsc::sync_channel(0);
    let other = waiting_publisher(&f, waiting, finished);
    started.recv_timeout(Duration::from_secs(5)).unwrap();
    let library = f.library.clone();
    let main = f.main.clone();
    let writer = thread::spawn(move || {
        edit_now.recv_timeout(Duration::from_secs(5)).unwrap();
        LocalIndex::bind(&library, "demo", &main)
            .unwrap()
            .edit()
            .unwrap()
            .write(&manifest(5, "newest", "", false))
            .unwrap();
        edited.send(()).unwrap();
    });
    let mut sdk = Sdk::owned(Default::default(), false);
    let target = sdk.shared.clone();
    let during_write = published.clone();
    sdk.during_write = Some(Box::new(move || {
        editing.send(()).unwrap();
        committed.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(during_write.try_recv().is_err());
    }));
    let eagle = f.eagle(sdk);
    let first = Sync {
        local: &f.local,
        eagle: &eagle,
        expected: None,
    }
    .run(held)
    .unwrap();
    assert!(first.succeeded());
    assert!(
        matches!(first.local, LocalStage::Unchanged { revision } if revision == first_revision)
    );
    let first_bytes = target.borrow().bytes.clone();
    assert_eq!(
        serde_json::from_slice::<Value>(&first_bytes).unwrap()["payload"]["manifest"]["resources"]
            [0]["title"],
        "first"
    );
    writer.join().unwrap();
    other.join().unwrap();
    let (second, second_bytes) = published.recv().unwrap();
    assert!(second.succeeded());
    let second: Value = serde_json::from_slice(&second_bytes).unwrap();
    assert_eq!(
        second["payload"]["manifest"]["resources"][0]["title"],
        "newest"
    );
    assert_eq!(second["payload"]["parent"], sha(&first_bytes));
    assert_eq!(
        f.local.require().unwrap().manifest["resources"][0]["title"],
        "newest"
    );
}

#[test]
fn ordinary_sync_rejects_a_known_prior_revision_or_loss_of_an_exact_version_without_reading_eagle()
{
    let f = Fixture::new();
    let first = manifest(3, "first", "", false);
    f.seed(&first);
    let sdk = Sdk::owned(Default::default(), false);
    let target = sdk.shared.clone();
    let eagle = f.eagle(sdk);
    assert!(f.sync(&eagle, ITEM, None).succeeded());
    f.seed(&manifest(3, "second", "", false));
    assert!(f.sync(&eagle, ITEM, None).succeeded());
    f.seed(&first);
    let run = || {
        Sync {
            local: &f.local,
            eagle: &eagle,
            expected: None,
        }
        .run(f.journal(ITEM))
    };
    assert!(run().unwrap_err().contains("STALE_INDEX"));
    let mut fork = manifest(4, "fork", "", false);
    fork["resources"] = json!([]);
    fork["currentByLineage"] = json!({});
    f.seed(&fork);
    assert!(run().unwrap_err().contains("INDEX_FORK"));
    assert!(target.borrow().reads.is_empty());
    assert_eq!(target.borrow().writes, [ITEM, ITEM]);
}

#[test]
fn restore_will_not_replace_even_a_matching_local_snapshot_with_unsettled_imports() {
    let f = Fixture::new();
    let mut old = manifest(1, "old", "", false);
    let hash = "a".repeat(64);
    old["pendingImports"] = json!({"one": {"requestHash":hash,"basis":hash,"prior":hash,"ref":"A@v2","reservesId":false}});
    f.seed(&old);
    let bytes = fs::read(&f.main).unwrap();
    let sdk = Sdk::owned(
        RefCell::new(Target {
            bytes: index::encode_fixed(Some(ITEM), None, None, &old),
            ..Default::default()
        }),
        false,
    );
    let eagle = f.eagle(sdk);
    assert!(
        restore_from(&f.local, &eagle, f.journal(ITEM))
            .unwrap_err()
            .contains("unsettled import receipts")
    );
    assert_eq!(fs::read(&f.main).unwrap(), bytes);
}
