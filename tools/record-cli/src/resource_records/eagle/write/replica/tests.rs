use super::*;
use crate::resource_records::eagle::http::{CallError, Original, Tool, Transport};
use serde_json::{Value, json};
use std::{cell::RefCell, fs, path::PathBuf};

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
fn submission_retains_candidate_until_explicit_confirmation() {
    let f = Fixture::new();
    f.seed(&manifest(1, "published", "text", true));
    let sdk = Sdk::owned(Default::default(), false);
    let target = sdk.shared.clone();
    target.borrow_mut().defer_replace = true;
    let eagle = f.eagle(sdk);
    let report = f.sync(&eagle, ITEM, None);
    assert!(report.succeeded(), "{report:?}");
    let IndexStage::Submitted { candidate_sha256 } = report.index else {
        panic!("{report:?}")
    };
    assert_eq!(report.item_id, ITEM);
    assert!(matches!(report.display, DisplayStage::NotAttempted));
    let candidate = target.borrow().in_flight_source.clone().unwrap();
    assert_eq!(sha(&fs::read(&candidate).unwrap()), candidate_sha256);
    let retry = f.sync(&eagle, ITEM, None);
    assert!(
        matches!(retry.index, IndexStage::Pending { candidate_sha256: digest, .. } if digest == candidate_sha256)
    );
    assert!(target.borrow().reads.is_empty());
    let busy = f.confirm(&eagle, false);
    assert!(
        matches!(busy.index, IndexStage::Unknown { candidate_sha256: digest, detail } if digest == candidate_sha256 && detail.contains("BUSY"))
    );
    let applied = target.borrow_mut().in_flight_source.take().unwrap();
    target.borrow_mut().bytes = fs::read(applied).unwrap();
    let confirmed = f.confirm(&eagle, false);
    assert!(
        matches!(confirmed.index, IndexStage::Confirmed { target_sha256 } if target_sha256 == candidate_sha256)
    );
    assert!(!candidate.exists());
    assert!(matches!(
        f.sync(&eagle, ITEM, None).index,
        IndexStage::Unchanged { .. }
    ));
    assert_eq!(target.borrow().reads, [ITEM, ITEM]);
    assert!(target.borrow().display_calls.is_empty());
    assert_eq!(target.borrow().writes, [ITEM]);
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
    let offered = f.sync(&eagle, ITEM, None).index;
    assert!(matches!(offered, IndexStage::Unknown { .. }));
    let candidate_bytes = target.borrow().bytes.clone();
    let digest = sha(&candidate_bytes);
    let candidate = f.journal(ITEM).candidate(&digest);
    let receipt = state_file(f.root.path(), ".receipt.json");
    let pending = fs::read(&receipt).unwrap();
    let undecodable_bytes = b"not JSON: synthetic third readback";
    target.borrow_mut().bytes = undecodable_bytes.to_vec();
    let alias =
        LocalIndex::bind(&f.library, "demo", &f.root.path().join("unrelated.json")).unwrap();
    let alias_journal = || f.journal_for(&alias, ITEM);
    let retried = f.try_sync(&alias, &eagle, ITEM, None).unwrap();
    assert!(
        matches!(retried.index, IndexStage::Unknown { candidate_sha256, detail }
        if candidate_sha256 == digest && detail.contains("lost SDK reply"))
    );
    assert!(target.borrow().reads.is_empty());
    assert_readback_mismatch(&alias, &eagle, alias_journal(), &digest, undecodable_bytes);
    assert!(target.borrow().display_calls.is_empty());
    assert_eq!(fs::read(&candidate).unwrap(), candidate_bytes);
    assert_eq!(fs::read(receipt).unwrap(), pending);
    assert_other_targets_have_no_pending_candidate(&f);
    target.borrow_mut().bytes = candidate_bytes;
    let restored = restore_from(&alias, &eagle, alias_journal()).unwrap();
    assert!(
        matches!(restored.index, IndexStage::Read { target_sha256 } if target_sha256 == digest)
    );
    assert!(matches!(restored.local, LocalStage::Saved { .. }));
    assert_eq!(
        alias.require().unwrap().manifest["resources"][0]["title"],
        "candidate"
    );
    assert_eq!(target.borrow().writes, [ITEM]);
    assert!(f.journal(ITEM).pending().unwrap().is_none());
}

fn assert_readback_mismatch(
    local: &LocalIndex,
    eagle: &Eagle,
    journal: Journal,
    expected: &str,
    observed: &[u8],
) {
    let report = confirm_from(local, eagle, journal, true).unwrap();
    assert!(
        matches!(report.index, IndexStage::Unknown { candidate_sha256, detail }
            if candidate_sha256 == expected && detail.contains(&sha(observed)))
    );
    assert!(matches!(report.display, DisplayStage::NotAttempted));
}

fn assert_other_targets_have_no_pending_candidate(f: &Fixture) {
    let other = LocalIndex::bind(&f.library.with_file_name("K.library"), "demo", &f.main).unwrap();
    for (local, item) in [(&f.local, "FIXED-B"), (&other, ITEM)] {
        assert!(f.journal_for(local, item).pending().unwrap().is_none());
    }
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

#[test]
fn sync_releases_edit_lock_before_submission_and_contended_locks_report_busy() {
    let f = Fixture::new();
    f.seed(&manifest(4, "first", "", false));
    let library = f.library.clone();
    let main = f.main.clone();
    let root = f.root.path().to_owned();
    let mut sdk = Sdk::owned(Default::default(), false);
    let target = sdk.shared.clone();
    sdk.during_write = Some(Box::new(move || {
        let local = LocalIndex::bind(&library, "demo", &main).unwrap();
        assert!(
            matches!(Journal::in_root(&local, ITEM, &root), Err(e) if e.contains("REPLICA_BUSY"))
        );
        local
            .edit()
            .unwrap()
            .write(&manifest(5, "newest", "", false))
            .unwrap();
    }));
    let eagle = f.eagle(sdk);
    {
        let _edit = f.local.edit().unwrap();
        let result = f.try_sync(&f.local, &eagle, ITEM, None);
        assert!(matches!(result, Err(e) if e.contains("EDIT_BUSY")));
        assert!(target.borrow().reads.is_empty() && target.borrow().writes.is_empty());
    }
    let report = f.sync(&eagle, ITEM, None);
    assert!(
        matches!(report.index, IndexStage::Submitted { .. }),
        "{report:?}"
    );
    let fixed = serde_json::from_slice::<Value>(&target.borrow().bytes).unwrap();
    assert_eq!(
        fixed["payload"]["manifest"]["resources"][0]["title"],
        "first"
    );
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
    assert!(f.confirm(&eagle, false).succeeded());
    f.seed(&manifest(3, "second", "", false));
    assert!(f.sync(&eagle, ITEM, None).succeeded());
    assert!(f.confirm(&eagle, false).succeeded());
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
    assert_eq!(target.borrow().reads, [ITEM, ITEM]);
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
