use super::*;

pub(super) fn partial_failures_snapshot(fixture: &Fixture) -> Value {
    let mut records = Vec::new();
    for (id, behavior) in [
        ("AMBIGUOUS", None),
        ("DELETED", None),
        ("FIXED", None),
        ("REJECTED", Some(Behavior::Reject)),
        ("NOT-SENT", Some(Behavior::NotSent)),
        ("LOST", Some(Behavior::SaveThenDisconnect)),
        ("TRUNCATED", Some(Behavior::DropLastCharacter)),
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
        records.push(record(id, id, vec![v]));
    }
    fixture.0.borrow_mut().items.get_mut("DELETED").unwrap()["isDeleted"] = json!(true);
    manifest(records, json!({}))
}

pub(super) fn assert_partial_writes(fixture: &Fixture) {
    let state = fixture.0.borrow();
    assert_eq!(
        state
            .attempts
            .iter()
            .map(|p| p["id"].as_str().unwrap())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(["LOST", "NOT-SENT", "REJECTED", "TRUNCATED", "ZZ-OK"])
    );
    assert_eq!(state.attempts.len(), 5);
    assert_eq!(state.items["LOST"]["annotation"], "exact body");
    assert_eq!(state.items["REJECTED"]["annotation"], "manual");
    assert_eq!(state.items["TRUNCATED"]["annotation"], "exact bod");
    let patch = state
        .attempts
        .iter()
        .find(|p| p["id"] == "TRUNCATED")
        .unwrap();
    assert_eq!(patch["annotation"], "exact body");
}
