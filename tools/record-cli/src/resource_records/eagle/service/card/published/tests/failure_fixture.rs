use super::*;

// Arbitrary limits of these two test doubles only. Each individual version fits.
const FIXTURE_CAP: usize = 1000;

pub(super) fn capacity_annotation(id: &str, body: &str) -> String {
    format!("----- Title（{id}@v1） -----\n{body}\n\n----- Other（{id}@v2） -----\n尾")
}

pub(super) fn partial_failures_snapshot(fixture: &Fixture, long: &str) -> Value {
    let mut records = Vec::new();
    for (id, behavior) in [
        ("AMBIGUOUS", None),
        ("DELETED", None),
        ("FIXED", None),
        ("REJECTED", Some(Behavior::RejectOver(FIXTURE_CAP))),
        ("NOT-SENT", Some(Behavior::NotSent)),
        ("LOST", Some(Behavior::SaveThenDisconnect)),
        ("TRUNCATED", Some(Behavior::TruncateAt(FIXTURE_CAP))),
        ("ZZ-OK", None),
    ] {
        fixture.add(id, "manual", json!([]));
        if let Some(behavior) = behavior {
            fixture.0.borrow_mut().behaviors.insert(id.into(), behavior);
        }
        let origin = format!("{id}@v1");
        let mut v = version("v1", "Title", json!([]), "exact body", binding(id, &origin));
        if id == "AMBIGUOUS" {
            let mut incompatible = binding(id, &origin);
            incompatible["sha256"] = json!(REQUEST_HASH);
            v["members"] = json!([incompatible]);
        }
        let mut versions = vec![v];
        if matches!(
            behavior,
            Some(Behavior::RejectOver(_) | Behavior::TruncateAt(_))
        ) {
            versions[0]["snapshot"]["body"] = json!(long);
            versions.push(version(
                "v2",
                "Other",
                json!([]),
                "尾",
                binding(id, &origin),
            ));
        }
        records.push(record(id, id, versions));
    }
    fixture.0.borrow_mut().items.get_mut("DELETED").unwrap()["isDeleted"] = json!(true);
    manifest(records, json!({}))
}

pub(super) fn assert_partial_writes(fixture: &Fixture, long: &str) {
    let state = fixture.0.borrow();
    assert_eq!(
        state
            .attempts
            .iter()
            .map(|p| p["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["LOST", "NOT-SENT", "REJECTED", "TRUNCATED", "ZZ-OK"]
    );
    assert_eq!(state.items["LOST"]["annotation"], "exact body");
    assert_eq!(state.items["REJECTED"]["annotation"], "manual");
    for id in ["REJECTED", "TRUNCATED"] {
        let full = capacity_annotation(id, long);
        let patch = state.attempts.iter().find(|p| p["id"] == id).unwrap();
        assert_eq!(patch["annotation"], full, "{id}: client dropped text");
        if id == "TRUNCATED" {
            assert_eq!(
                state.items[id]["annotation"],
                full.chars().take(FIXTURE_CAP).collect::<String>()
            );
        }
    }
}
