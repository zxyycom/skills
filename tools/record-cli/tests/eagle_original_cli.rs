//! Windows loopback cross-check against the companion's SDK substitute and private settings writer.
#[cfg(windows)]
#[test]
fn native_fetch_uses_plugin_sdk_and_never_reuses_unbound_or_damaged_cache() {
    let status = std::process::Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/eagle-original-cli.cjs"
        ))
        .arg(env!("CARGO_BIN_EXE_resource-records"))
        .status()
        .expect("node is required to run the companion SDK fixture");
    assert!(
        status.success(),
        "Eagle original CLI fixture exited with {status}"
    );
}
