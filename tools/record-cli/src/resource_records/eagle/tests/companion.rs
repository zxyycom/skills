//! Fixed-index readback and card behavior with isolated fixtures.
mod display;
mod guards;
mod lifecycle;
use super::*;
fn plugin_fixture(file: &str, name: &str) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(file);
    let result = std::process::Command::new("node")
        .args(["--test", "--test-reporter=tap", "--test-name-pattern", name])
        .arg(fixture)
        .output()
        .expect("Node is required for the offline Eagle plugin fixtures");
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(
        result.status.success() && stdout.lines().any(|line| line == format!("ok 1 - {name}")),
        "{stdout}\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

const REGISTER_ONLY: &str = "library_id: fixture\noperations:\n  - {action: register, ref: R@v1, source: unique-file-name.png, title: Original, tags: [original]}\n";
const ADD_EVIDENCE: &str =
    "  - {action: relation-add, id: e, from: R@v1, to: evidence, type: evidence, terminal: true}\n";

#[test]
fn registration_readback_requires_complete_revision_not_only_logical_manifest() {
    use fixture::ReplaceFixture::{
        SaveWithDifferentObject, SaveWithTrailingNewline, SaveWithoutReceipt,
    };
    for (outcome, expected, observed_id) in [
        (SaveWithTrailingNewline, "unknown", "CREATED-1"),
        (SaveWithDifferentObject, "unknown", "SUBSTITUTE"),
        (SaveWithoutReceipt, "applied", "CREATED-1"),
    ] {
        let f = Fixture::new();
        let index = f.fixed(&json!({"schemaVersion":2,"libraryId":"fixture","idHighWater":0,"currentByLineage":{},"receipts":{},"cardPlans":{},"resources":[],"relations":[]}));
        f.source();
        f.probe.borrow_mut().replacement = Some(outcome);
        let target = Target {
            library_id: "fixture".into(),
            library_path: f.probe.borrow().path.clone(),
        };
        let report = serde_json::to_value(
            batch::apply(
                &Request::parse(&format!("{REGISTER_ONLY}{ADD_EVIDENCE}")).unwrap(),
                &f.tmp.path().join("request.yaml"),
                &target,
                &mut f.reopen_fixed(),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(report["operations"][0]["status"], expected, "{report}");
        let read = f.reopen_fixed().current().unwrap();
        assert_eq!(
            read.record("R").unwrap().versions[0]
                .file
                .as_ref()
                .unwrap()
                .locator,
            observed_id
        );
        assert_eq!(
            report["operations"][0]["evidence"]["object"]["itemId"],
            observed_id
        );
        if expected == "unknown" {
            assert_eq!(report["operations"][1]["status"], "not-executed");
            assert_eq!(
                fs::read(&index).unwrap().ends_with(b"\n"),
                matches!(outcome, SaveWithTrailingNewline)
            );
            assert_eq!(f.probe.borrow().replacements, 1);
        } else {
            assert_eq!(report["operations"][1]["status"], "applied", "{report}");
            assert_eq!(f.probe.borrow().replacements, 2);
        }
    }
}
