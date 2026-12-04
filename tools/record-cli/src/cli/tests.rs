use super::*;
use crate::{
    protocol::Diagnostic,
    source::RelativePath,
    transaction::{TransactionOutcome, TxStatus},
};
#[test]
fn transaction_failure_keeps_unknown_paths_and_withholds_review() {
    let diagnostic = Diagnostic {
        code: "restore-failed".into(),
        message: "changed".into(),
        path: None,
        target: None,
        cause_category: None,
        operation: None,
        detail: None,
        reason: None,
        recovery: None,
    };
    let mut outcome = TransactionOutcome {
        status: TxStatus::Error,
        value: Some(()),
        planned_value: None,
        changed: true,
        committed: false,
        written_paths: vec![],
        unknown_paths: vec![RelativePath::new("resources/owner/item").unwrap()],
        errors: vec![diagnostic],
    };
    let (verified, body) = transaction_body(&mut outcome, |_| {
        panic!("failed transaction cannot emit review")
    });
    assert!(!verified);
    assert_eq!(body["unknownPaths"][0], "resources/owner/item");
    assert!(body.get("relationReview").is_none());
    let envelope = transaction_failure_envelope("set-relations", &outcome, body);
    assert_eq!(envelope["ok"], false);
    assert_eq!(envelope["diagnostics"][0]["code"], "restore-failed");
    assert_eq!(envelope["version"], 2);
    assert!(
        envelope["error"]["recovery"]
            .as_str()
            .unwrap()
            .contains("Inspect")
    );
}
