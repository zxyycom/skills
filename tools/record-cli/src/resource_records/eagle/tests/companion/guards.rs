use super::plugin_fixture;

#[test]
fn companion_refuses_unbound_or_invalid_offers_and_never_replays_claimed_work() {
    plugin_fixture("eagle-service-offers.test.cjs", "one-way offer guards");
}

#[test]
fn companion_does_not_invoke_sdk_when_binding_is_revoked_during_target_read() {
    plugin_fixture("eagle-service-offers.test.cjs", "withdrawn one-way offer");
}
