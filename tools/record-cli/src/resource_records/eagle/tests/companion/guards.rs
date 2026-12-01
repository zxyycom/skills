use super::lifecycle::plugin_fixture;

#[test]
fn companion_refuses_unbound_or_invalid_offers_and_never_replays_claimed_work() {
    plugin_fixture("one-way offer guards");
}

#[test]
fn companion_does_not_invoke_sdk_when_binding_is_revoked_during_target_read() {
    plugin_fixture("withdrawn one-way offer");
}
