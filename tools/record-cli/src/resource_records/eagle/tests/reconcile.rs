//! Cross-boundary proof for a published Eagle registration with a lost receipt.

use super::*;
use batch::{ConfirmationAuthorization, confirm_current_state, inspect_confirmation};

#[test]
fn confirmed_registration_reobserves_published_bytes_without_reimporting() {
    let f = Fixture::new();
    let source = f.source();
    let mut adapter = f.reopen();
    adapter.initialize_current_index(true).unwrap();
    let target = Target {
        adapter: "eagle".into(),
        library_id: "fixture".into(),
        library_path: f.probe.borrow().path.clone(),
        recovery_dir: f.tmp.path().join("recovery"),
    };
    fs::create_dir(&target.recovery_dir).unwrap();
    let yaml = format!(
        "library_id: fixture\noperations:\n  - {{action: register, ref: R@v1, source: unique-file-name.png, expected_sha256: {}, tags: [original]}}\n  - {{action: metadata-update, id: R, expected: {{tags: [original]}}, set: {{tags: [suffix]}}}}\n",
        source.sha256
    );
    let request_path = f.tmp.path().join("request.yaml");
    fs::write(&request_path, &yaml).unwrap();
    f.probe.borrow_mut().lose_update_receipt_after_save = true;
    let stopped = batch::apply(
        &Request::parse(&yaml).unwrap(),
        &request_path,
        &target,
        &mut adapter,
    )
    .unwrap();
    assert!(!stopped.is_applied());
    let stopped = serde_json::to_value(stopped).unwrap();
    assert_eq!(stopped["operations"][0]["status"], "unknown", "{stopped}");
    assert_eq!(
        stopped["operations"][1]["status"], "not-executed",
        "{stopped}"
    );
    let journal = Path::new(stopped["journal"].as_str().unwrap());
    let before = fs::read(journal).unwrap();
    fs::remove_file(&source.path).unwrap();

    let mut reader = f.reopen();
    let current = reader.current().unwrap();
    let published = current.record("R").unwrap();
    assert_eq!(published.tags, ["original"]);
    let file = published.versions[0].file.as_ref().unwrap();
    let (original, writes) = {
        let p = f.probe.borrow();
        let item = p
            .items
            .iter()
            .find(|item| item["id"] == file.locator)
            .unwrap();
        (
            PathBuf::from(item["filePath"].as_str().unwrap()),
            (p.adds, p.updates),
        )
    };
    let preview =
        serde_json::to_value(inspect_confirmation(&target, journal, 1, &mut reader).unwrap())
            .unwrap();
    assert_eq!(preview["confirmed"], false);
    assert_eq!(
        preview["currentEvidence"]["object"]["sha256"],
        source.sha256
    );
    assert_eq!(preview["currentEvidence"]["object"]["itemId"], file.locator);
    assert_eq!(fs::read(journal).unwrap(), before);
    let confirm = |reader: &mut Eagle| {
        confirm_current_state(
            &target,
            journal,
            1,
            ConfirmationAuthorization {
                value: preview["confirmationValue"].as_str().unwrap(),
                operator: "fixture reviewer",
                reason: "independently observed the published registration",
            },
            reader,
        )
    };

    fs::write(&original, b"fingerprint no longer matches").unwrap();
    assert!(confirm(&mut reader).is_err());
    assert_eq!(fs::read(journal).unwrap(), before);
    fs::write(&original, b"exact source bytes").unwrap();

    let confirmed = serde_json::to_value(confirm(&mut reader).unwrap()).unwrap();
    assert_eq!(confirmed["confirmed"], true);
    assert_eq!(confirmed["historicalStatus"], "unknown");
    assert_eq!(confirmed["receiptRecorded"], false);
    assert_eq!(confirmed["notExecutedOperations"], json!([2]));
    let after = fs::read(journal).unwrap();
    let appended = after.strip_prefix(before.as_slice()).unwrap();
    assert_eq!(std::str::from_utf8(appended).unwrap().lines().count(), 1);
    let next = f.reopen().current().unwrap();
    assert_eq!(next.revision, current.revision);
    assert_eq!(next.record("R").unwrap().tags, ["original"]);
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.updates), writes);
}
