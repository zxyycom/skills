use super::{plugin_fixture, *};

#[test]
fn fixed_index_accepts_v2_upgrade_and_refuses_downgrade_before_sdk() {
    let f = Fixture::writable_fixed(json!([]));
    let writer = f.reopen_fixed();
    let old = writer.load().unwrap();
    let v2 = json!({"schemaVersion":2,"libraryId":"fixture","resources":[],"relations":[],
        "idHighWater":0,"currentByLineage":{},"cardPlans":{},"receipts":{}});
    let mut offered = None;
    writer.publish(&old.revision, &v2, &mut offered).unwrap();
    let upgraded = f.reopen_fixed().load().unwrap();
    assert_eq!(upgraded.manifest, v2);
    assert_eq!(offered.as_deref(), Some(upgraded.revision.as_str()));
    let mut declined = None;
    let err = writer
        .publish(&upgraded.revision, &old.manifest, &mut declined)
        .unwrap_err();
    assert!(err.to_string().contains("downgrade"), "{err}");
    assert!(declined.is_none());
    assert_eq!(f.probe.borrow().replacements, 1);
    assert_eq!(f.reopen_fixed().load().unwrap().revision, upgraded.revision);
}

#[test]
fn companion_refuses_unbound_or_invalid_offers_and_never_replays_claimed_work() {
    plugin_fixture("eagle-service-offers.test.cjs", "one-way offer guards");
}

#[test]
fn companion_does_not_invoke_sdk_when_binding_is_revoked_during_target_read() {
    plugin_fixture("eagle-service-offers.test.cjs", "withdrawn one-way offer");
}
