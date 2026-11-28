use super::*;

#[test]
fn register_rejects_sources_outside_root_and_links() {
    let fixture = Fixture::new();
    let root = fixture.request_file.with_file_name("approved");
    let outside = fixture.request_file.with_file_name("outside");
    fs::create_dir(&root).unwrap();
    fs::write(&outside, b"not approved").unwrap();
    let make_request = |root: &str, source: &str| {
        format!(
            "library_id: demo\npath_root: {root}\noperations:\n  - {{action: register, ref: A@v1, source: {source}}}\n"
        )
    };
    assert!(
        Request::parse(&make_request("approved", "../outside"))
            .unwrap_err()
            .contains("beneath path_root")
    );
    fs::hard_link(&outside, root.join("linked-file")).unwrap();
    let linked = Request::parse(&make_request("approved", "linked-file")).unwrap();
    assert!(
        linked
            .preview(&fixture.request_file)
            .unwrap_err()
            .contains("unlinked file")
    );
    let mut adapter = Adapter::default();
    assert!(
        apply(
            &linked,
            &fixture.request_file,
            &fixture.target,
            &mut adapter
        )
        .is_err()
    );
    assert!(adapter.prepared.is_empty());

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        fs::write(root.join("inside"), b"also refuse internal links").unwrap();
        symlink(root.join("inside"), root.join("internal-alias")).unwrap();
        symlink(root.parent().unwrap(), root.join("external-dir")).unwrap();
        symlink(&root, root.with_file_name("alias-root")).unwrap();
        for (root, source) in [
            ("approved", "internal-alias"),
            ("approved", "external-dir/outside"),
            ("alias-root", "inside"),
        ] {
            let request = Request::parse(&make_request(root, source)).unwrap();
            assert!(
                request.preview(&fixture.request_file).is_err(),
                "{root}/{source}"
            );
        }
    }
}

const SYNTHETIC_SHA: &str = "b3cc0475bb78a5026098858e9889acf666d31062d513d303314eca31d36e72f2";

#[test]
fn register_expected_digest_mismatch_blocks_the_entire_batch() {
    let fixture = Fixture::new();
    let source = fixture.request_file.with_file_name("original.bin");
    fs::write(&source, b"synthetic").unwrap();
    let yaml = format!(
        "library_id: demo\noperations:\n  - {{action: relation-remove, id: one}}\n  - {{action: register, ref: A@v1, source: original.bin, expected_sha256: {SYNTHETIC_SHA}}}\n"
    );
    let pinned = Request::parse(&yaml).unwrap();
    let preview = to_value(pinned.preview(&fixture.request_file).unwrap()).unwrap();
    assert_eq!(preview["operations"][1]["sha256"], SYNTHETIC_SHA);
    assert!(Request::parse(&yaml.replace(SYNTHETIC_SHA, &SYNTHETIC_SHA.to_uppercase())).is_err());
    fs::write(source, b"different bytes").unwrap();
    let static_error = pinned.preview(&fixture.request_file).unwrap_err();
    assert!(
        static_error.contains("operation 2: expected_sha256 mismatch"),
        "{static_error}"
    );
    let mut adapter = Adapter::default();
    let error = apply(
        &pinned,
        &fixture.request_file,
        &fixture.target,
        &mut adapter,
    )
    .err()
    .expect("must reject");
    assert!(error.contains("operation 2: expected_sha256 mismatch"));
    assert!(adapter.prepared.is_empty() && adapter.committed.is_empty());
    assert_eq!(
        fs::read_dir(&fixture.target.recovery_dir).unwrap().count(),
        0
    );
}

#[test]
fn register_stages_verified_bytes_and_rejects_source_identity_replacement() {
    let fixture = Fixture::new();
    let path = fixture.request_file.with_file_name("original.bin");
    fs::write(&path, b"synthetic").unwrap();
    let yaml =
        "library_id: demo\noperations:\n  - {action: register, ref: A@v1, source: original.bin}\n";
    let mut adapter = Adapter {
        swap_source: Some(path),
        ..Default::default()
    };
    let rejected = fixture.apply(yaml, &mut adapter);
    let reason = rejected.operations[0]
        .observation
        .reason
        .as_deref()
        .unwrap();
    assert!(reason.contains("changed file identity"), "{reason}");
    assert!(adapter.committed.is_empty());

    let mut adapter = Adapter::default();
    assert!(fixture.apply(yaml, &mut adapter).is_applied());
    let staged = adapter.staged_source.unwrap();
    assert_eq!(staged.path.file_name().unwrap(), "original.bin");
    assert!(
        staged
            .path
            .starts_with(fixture.target.recovery_dir.canonicalize().unwrap())
    );
    assert_eq!(staged.sha256, SYNTHETIC_SHA);
    assert_eq!(adapter.staged_bytes, b"synthetic");
    assert!(
        !staged.path.exists(),
        "temporary original-byte copy was retained"
    );
}
