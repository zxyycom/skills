//! Public CLI dispatch in isolated children against synthetic V4 and original services.
mod fixture;

use fixture::{Fixture, ITEM, SOURCE, assert_binding, evidence, operation};
use serde_json::json;

#[test]
fn blocked_native_add_excludes_same_key_but_leaves_another_cli_free_to_edit() {
    fixture::dispatch_child_if_requested();
    let mut f = Fixture::new();
    let import = f.registration();
    let before = f.index_bytes();
    let first = f.start_batch(&import);
    let add = f.await_add();
    assert_eq!(f.index_bytes(), before, "native Add is not a local commit");
    let wire_before = f.stats();

    // These are separate CLI processes, while the first process lacks an Add response.
    let competing = f.batch(&import, 1);
    assert!(
        competing["reason"]
            .as_str()
            .unwrap()
            .contains("IMPORT_IN_PROGRESS")
    );
    assert_eq!(f.index_bytes(), before);
    let edit = f.write_request(
        "edit",
        "library_id: demo\noperations:\n- {action: metadata-update, ref: 'A@v1', expected: {body: ''}, set: {body: 'Edited during Add'}}\n",
    );
    assert_eq!(f.batch(&edit, 0)["status"], "applied");
    assert_eq!(
        f.stats(),
        wire_before,
        "neither competing request should reach Eagle"
    );
    assert_eq!(
        f.record("A")["versions"][0]["snapshot"]["body"],
        "Edited during Add"
    );
    f.command("confirm");

    let done = first.result(0);
    assert_binding(evidence(&done), &add);
    let registered = f.record("1");
    let file = &registered["versions"][0]["file"];
    assert_eq!(file["objectId"], ITEM);
    assert_eq!(file["sha256"], add["sha256"]);
    assert_eq!(file["filename"], SOURCE);
    assert_eq!(
        f.record("A")["versions"][0]["snapshot"]["body"],
        "Edited during Add"
    );
    let saved = f.index_bytes();
    let replay = f.batch(&import, 0);
    assert_eq!(evidence(&replay)["replayed"], true);
    assert_binding(evidence(&replay), &add);
    let changed = f.write_request(
        "conflict",
        &f.registration_yaml().replace("Original", "Changed"),
    );
    let rejected = f.batch(&changed, 1);
    assert!(
        rejected["reason"]
            .as_str()
            .unwrap()
            .contains("REQUEST_CONFLICT")
    );
    assert_eq!(f.index_bytes(), saved);
    let calls = f.stats();
    assert_eq!(calls["adds"], 1);
    assert_eq!(calls["lookups"], json!([ITEM]));
}

#[test]
fn disconnected_add_without_item_id_reuses_key_after_edit_lock_timeout() {
    let mut f = Fixture::new();
    let import = f.registration();
    let before = f.index_bytes();
    let cli = f.start_batch(&import);
    let add = f.await_add();
    let lock = f.hold_edit();
    f.command("disconnect");
    let failed = cli.result(1);
    assert_lock_timeout(
        &failed,
        "unknown",
        "Eagle import unknown; local index not committed",
    );
    assert_eq!(operation(&failed)["status"], "unknown");
    assert!(evidence(&failed).get("itemId").is_none(), "{failed}");
    assert_eq!(f.index_bytes(), before);
    let receipt = f.only_import_receipt();
    assert_eq!(receipt["state"], json!({"status":"unknown"}));
    assert_eq!(receipt["filename"], SOURCE);
    assert_eq!(receipt["sha256"], add["sha256"]);
    let before_retry = f.stats();
    assert_eq!(
        before_retry["lookups"],
        json!([]),
        "no item ID was returned to read back"
    );
    drop(lock);

    let recovered = f.batch(&import, 0);
    assert_binding(evidence(&recovered), &add);
    let calls = f.stats();
    assert_eq!(calls["adds"], 1);
    assert_eq!(calls["lookups"], json!([ITEM]));
    let queries = calls["queries"].as_array().unwrap();
    let retry_start = before_retry["queries"].as_array().unwrap().len();
    assert_eq!(queries[retry_start]["tags"], json!([add["marker"]]));
    assert!(
        queries[retry_start + 1..]
            .iter()
            .any(|q| q["ids"] == json!([ITEM]))
    );
}

#[test]
fn confirmed_add_retains_receipt_when_edit_lock_cannot_be_reacquired() {
    let mut f = Fixture::new();
    let import = f.registration();
    let before = f.index_bytes();
    let cli = f.start_batch(&import);
    let add = f.await_add();
    let lock = f.hold_edit();
    f.command("confirm");
    let failed = cli.result(1);
    assert_lock_timeout(
        &failed,
        "confirmed",
        "Eagle imported; local index not committed",
    );
    assert_eq!(operation(&failed)["status"], "not-applied");
    assert_eq!(evidence(&failed)["itemId"], ITEM);
    assert_eq!(f.index_bytes(), before);
    assert_eq!(f.only_import_receipt()["state"]["status"], "confirmed");
    assert_eq!(f.stats()["lookups"], json!([ITEM]));
    drop(lock);

    // After confirmation, the durable receipt must work even after the display is changed.
    f.command("display");
    assert_eq!(f.event()["event"], "displayed");
    let restored = f.batch(&import, 0);
    assert_binding(evidence(&restored), &add);
    let calls = f.stats();
    assert_eq!(calls["adds"], 1);
    assert_eq!(calls["lookups"], json!([ITEM, ITEM]));
}

fn assert_lock_timeout(report: &serde_json::Value, import: &str, reason: &str) {
    assert!(
        report["reason"].as_str().unwrap().contains("EDIT_BUSY"),
        "{report}"
    );
    assert!(
        report["reason"]
            .as_str()
            .unwrap()
            .contains("after 6 retries"),
        "{report}"
    );
    assert!(
        operation(report)["reason"]
            .as_str()
            .unwrap()
            .contains(reason),
        "{report}"
    );
    assert_eq!(evidence(report)["importStatus"], import);
    assert_eq!(evidence(report)["localCommitted"], false);
    assert_eq!(evidence(report)["indexPublished"], false);
}
