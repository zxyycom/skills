//! Native Windows sync/restore across the companion loopback and SDK substitute.
#[cfg(windows)]
#[test]
fn native_sync_uses_the_replacement_receipt_and_reconciles_a_lost_reply_without_replay() {
    let status = std::process::Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/eagle-replace-cli.cjs"
        ))
        .arg(env!("CARGO_BIN_EXE_resource-records"))
        .status()
        .expect("node is required to run the companion SDK fixture");
    assert!(
        status.success(),
        "Eagle replacement CLI fixture exited with {status}"
    );
}
