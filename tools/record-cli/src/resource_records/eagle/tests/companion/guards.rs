use super::{plugin_fixture, *};

#[test]
fn fixed_index_accepts_v2_upgrade_and_refuses_downgrade_before_sdk() {
    let f = Fixture::new();
    let v1 = json!({"schemaVersion":1,"libraryId":"fixture","resources":[],"relations":[]});
    let path = f.fixed(&v1);
    f.probe.borrow_mut().replacement = Some(fixture::ReplaceFixture::SaveWithoutReceipt);
    let prior = sha(&fs::read(path).unwrap());
    let writer = f.reopen_fixed();
    assert!(writer.load().err().unwrap().contains("MIGRATION_REQUIRED"));
    let migrated = writer.migrate_fixed_index(&prior, true).unwrap();
    let upgraded = f.reopen_fixed().load().unwrap();
    assert_eq!(upgraded.manifest["schemaVersion"], 2);
    assert_eq!(migrated["revision"], upgraded.revision);
    let mut declined = None;
    let err = writer
        .publish(&upgraded.revision, &v1, &mut declined)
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
