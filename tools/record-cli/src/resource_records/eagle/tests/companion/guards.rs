use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

struct Offer {
    dir: tempfile::TempDir,
    request: Value,
}

impl Offer {
    fn new(fixture: &Mailbox, prior: &str, next: Option<&[u8]>) -> Self {
        let dir = tempfile::Builder::new()
            .prefix("rr-eagle-")
            .tempdir_in(&fixture.dir)
            .unwrap();
        if let Some(bytes) = next {
            fs::write(dir.path().join("fixed-index.json"), bytes).unwrap();
        }
        let request = json!({
            "format":"resource-records-eagle-service-v1", "action":if next.is_some() {"replace"} else {"probe"},
            "requestId":dir.path().file_name().unwrap().to_str().unwrap(), "itemId":"FIXED",
            "libraryId":"fixture", "library":fixture.f.probe.borrow().path, "prior":prior,
            "next":next.map(sha), "expiresAt":now_ms() + 20_000,
        });
        Self { dir, request }
    }

    fn publish(&self, fixture: &Mailbox) {
        fs::write(
            self.dir.path().join("request.json"),
            self.request.to_string(),
        )
        .unwrap();
        wake(fixture);
    }

    fn receipt(&self) -> Value {
        let path = self.dir.path().join("receipt.json");
        wait_file(&path);
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    fn wait_for_processed_entry(&self, fixture: &Mailbox) {
        let root = fixture.f.tmp.path();
        let job = self.request["requestId"].as_str().unwrap();
        fs::write(root.join("observe-job"), job).unwrap();
        wake(fixture);
        wait_file(&root.join(format!("visited-{job}")));
    }
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
}

fn wake(fixture: &Mailbox) {
    // Same root-only wake shape as the Rust transport (no recursive polling).
    let wake = tempfile::Builder::new()
        .prefix("wake-")
        .tempfile_in(&fixture.dir)
        .unwrap();
    drop(wake);
}

fn candidate(prior: &str, id: &str) -> Vec<u8> {
    candidate_schema(prior, id, 1)
}

fn candidate_schema(prior: &str, id: &str, schema: u8) -> Vec<u8> {
    let mut manifest =
        json!({"schemaVersion":schema,"libraryId":"fixture","resources":[],"relations":[]});
    if schema == 2 {
        for key in ["currentByLineage", "receipts", "cardPlans"] {
            manifest[key] = json!({});
        }
        manifest["idHighWater"] = json!(0);
    }
    let payload = json!({"itemId":id,"parent":prior,"seedTag":null,
        "manifest":manifest})
    .to_string();
    format!(
        r#"{{"format":"resource-records-fixed-index-v1","sha256":"{}","payload":{payload}}}"#,
        sha(payload.as_bytes())
    )
    .into_bytes()
}

#[test]
fn fixed_index_accepts_v2_upgrade_and_refuses_downgrade_before_sdk() {
    let fixture = Mailbox::new();
    let _host = fixture.host("normal");
    for (schema, outcome) in [(2, "sdk-settled"), (2, "sdk-settled"), (1, "refused")] {
        let old = fs::read(&fixture.index).unwrap();
        let prior = sha(&old);
        let next = candidate_schema(&prior, "FIXED", schema);
        let offer = Offer::new(&fixture, &prior, Some(&next));
        offer.publish(&fixture);
        assert_eq!(offer.receipt()["outcome"], outcome);
        assert_eq!(
            fs::read(&fixture.index).unwrap(),
            if schema == 1 { old } else { next }
        );
    }
    assert_eq!(fixture.calls(), "FIXED\nFIXED\n");
}

#[test]
fn companion_refuses_unbound_or_invalid_offers_and_never_replays_claimed_work() {
    let fixture = Mailbox::new();
    let _host = fixture.host("observe-job");
    let old = fs::read(&fixture.index).unwrap();
    let prior = sha(&old);
    let next = candidate(&prior, "FIXED");
    for (field, value) in [
        ("itemId", json!("OTHER")),
        ("library", json!(fixture.f.tmp.path())),
        ("expiresAt", json!(0)),
    ] {
        let mut offer = Offer::new(&fixture, &prior, Some(&next));
        offer.request[field] = value;
        offer.publish(&fixture);
        assert_eq!(offer.receipt()["outcome"], "refused", "{field}");
    }
    let stale = "a".repeat(64);
    let wrong_item = candidate(&prior, "OTHER");
    let stale_candidate = candidate(&stale, "FIXED");
    let mut bad_inner_hash = next.clone();
    let before_end = bad_inner_hash.len() - 2;
    bad_inner_hash.insert(before_end, b' ');
    for (old_hash, bytes) in [
        (&prior, &wrong_item),
        (&prior, &bad_inner_hash),
        (&stale, &stale_candidate),
    ] {
        let offer = Offer::new(&fixture, old_hash, Some(bytes));
        offer.publish(&fixture);
        assert_eq!(offer.receipt()["outcome"], "refused");
    }
    let mut injection = Offer::new(&fixture, &prior, Some(&next));
    injection.request["missingSource"] = json!(true);
    injection.publish(&fixture);
    injection.wait_for_processed_entry(&fixture);
    assert!(!injection.dir.path().join("receipt.json").exists());
    assert!(fixture.calls().is_empty());
    assert_eq!(fs::read(&fixture.index).unwrap(), old);

    let offer = Offer::new(&fixture, &prior, Some(&next));
    offer.publish(&fixture);
    assert_eq!(offer.receipt()["outcome"], "sdk-settled");
    // Re-present the original job with its prior state restored and no receipt.
    // Wait for completion of that directory entry, not another job's receipt.
    fs::write(&fixture.index, &old).unwrap();
    let receipt = offer.dir.path().join("receipt.json");
    fs::remove_file(&receipt).unwrap();
    offer.wait_for_processed_entry(&fixture);
    assert!(now_ms() < u128::from(offer.request["expiresAt"].as_u64().unwrap()));
    assert!(!receipt.exists());
    assert_eq!(fixture.calls(), "FIXED\n");
    assert_eq!(fs::read(&fixture.index).unwrap(), old);
}

#[test]
fn companion_does_not_invoke_sdk_when_binding_is_revoked_during_target_read() {
    let fixture = Mailbox::new();
    let _host = fixture.host("pause-target");
    let old = fs::read(&fixture.index).unwrap();
    let prior = sha(&old);
    let offer = Offer::new(&fixture, &prior, Some(&candidate(&prior, "FIXED")));
    offer.publish(&fixture);
    wait_file(&fixture.f.tmp.path().join("target-reading"));
    fs::remove_file(&fixture.config).unwrap();
    fs::write(fixture.f.tmp.path().join("release-target"), b"").unwrap();
    let receipt = offer.receipt();
    assert_eq!(receipt["outcome"], "refused");
    assert_eq!(receipt["code"], "unavailable");
    assert!(fixture.calls().is_empty());
    assert_eq!(fs::read(&fixture.index).unwrap(), old);
}
