use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn run(root: &Path, args: &[&str], expected_code: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_resource-records"))
        .arg("--root")
        .arg(root)
        .arg("--json")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(expected_code),
        "{args:?}: {output:?}"
    );
    assert!(output.stderr.is_empty(), "{args:?}: {output:?}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["ok"], expected_code == 0, "{args:?}: {result}");
    result
}

#[test]
fn malformed_metadata_fails_all_three_batch_modes_before_binding_the_library() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("missing-library");
    let request = dir.path().join("batch.yaml");
    fs::write(&request, "library_id: fixture\noperations:\n- {action: register, request_id: k, successor_of: '42@v1', set: [Proposed, [tag]]}").unwrap();
    let digest = "0".repeat(64);
    for flags in [
        &[][..],
        &["--preview"][..],
        &["--apply", "--expect-plan", &digest][..],
    ] {
        let mut args = vec![
            "batch",
            "--request-file",
            request.to_str().unwrap(),
            "--library-id",
            "fixture",
        ];
        args.extend_from_slice(flags);
        let error = run(&target, &args, 1);
        let message = error["error"]["message"].as_str().unwrap();
        assert!(
            message.contains("operation 1: set must be a YAML mapping"),
            "{error}"
        );
        assert!(!target.exists());
    }
}

#[test]
fn successor_cli_distinguishes_static_preview_binding_and_apply_authority() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("missing-library");
    let request = dir.path().join("batch.yaml");
    fs::write(&request,"library_id: fixture\noperations:\n- {action: register, request_id: stable, successor_of: '42@v1', set: {tags: []}}\n").unwrap();
    let base = ["batch", "--request-file", request.to_str().unwrap()];
    assert_eq!(run(&target, &base, 0)["result"]["status"], "static-passed");
    let invoke = |flags: &[&str], status| {
        let mut args = base.to_vec();
        args.extend_from_slice(flags);
        run(&target, &args, status)
    };
    let digest = "a".repeat(64);
    for flags in [
        &["--preview"][..],
        &["--expect-plan", &digest],
        &["--preview", "--apply", "--library-id", "fixture"],
        &[
            "--apply",
            "--library-id",
            "fixture",
            "--expect-plan",
            "not-a-digest",
        ],
    ] {
        assert_eq!(invoke(flags, 2)["error"]["code"], "invalid-arguments");
    }
    fs::create_dir(&target).unwrap();
    let no_digest = invoke(&["--apply", "--library-id", "fixture"], 1);
    assert!(
        no_digest["result"]["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("Markdown cannot represent register losslessly"),
        "{no_digest}"
    );
    let unsupported = invoke(&["--preview", "--library-id", "fixture"], 1);
    assert!(
        unsupported["error"]["message"]
            .as_str()
            .unwrap()
            .contains("read-only batch plan")
    );
    assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    // Cross the real CLI -> Eagle binding boundary without contacting an
    // active library: no fixed ID means Eagle must stop before transport setup.
    let output = Command::new(env!("CARGO_BIN_EXE_resource-records"))
        .env_remove("RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID")
        .args(["--json", "--adapter", "eagle", "--library"])
        .arg(&target)
        .args(["--library-id", "fixture", "--preview"])
        .args(base)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(error["error"]["code"], "index-required", "{error}");
    assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
}

#[test]
fn cli_static_checks_multi_registration_and_rejects_forged_identity() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("absent-library");
    let request = temp.path().join("batch.yaml");
    fs::write(temp.path().join("one.png"), b"one").unwrap();
    fs::write(temp.path().join("two.png"), b"two").unwrap();
    let yaml = "library_id: fixture\nrequest_id: batch\noperations:\n  - {action: register, target_id: auto, title: One, source: one.png}\n  - {action: register, target_id: auto, title: Two, source: two.png}\n";
    fs::write(&request, yaml).unwrap();
    let args = ["batch", "--request-file", request.to_str().unwrap()];
    let result = run(&root, &args, 0);
    assert_eq!(result["result"]["status"], "static-passed");
    assert_eq!(result["result"]["operations"].as_array().unwrap().len(), 2);
    fs::write(
        &request,
        yaml.replace("title: Two", "request_id: forged, title: Two"),
    )
    .unwrap();
    assert!(
        run(&root, &args, 1)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("per-item request_id")
    );
    assert!(!root.exists());
}

#[test]
fn markdown_preview_does_not_require_or_create_a_library() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("absent-library");
    let request = temp.path().join("batch.yaml");
    let yaml = "library_id: fixture\noperations:\n  - {action: metadata-update, id: A, expected: {tags: [original]}, set: {tags: [changed]}}\n";
    let mut bytes = yaml.as_bytes().to_vec();
    bytes.push(b'#');
    bytes.resize(1024 * 1024, b'x');
    let args = [
        "batch",
        "--request-file",
        request.to_str().unwrap(),
        "--library-id",
        "fixture",
    ];
    fs::write(&request, &bytes).unwrap();
    let output = run(&root, &args, 0);
    assert_eq!(output["result"]["status"], "static-passed");
    assert!(
        output["result"]["operations"][0]["unchecked"]
            .as_array()
            .unwrap()
            .contains(&json!("library identity"))
    );
    assert_eq!(fs::read(&request).unwrap(), bytes);
    bytes.push(b'x');
    fs::write(&request, &bytes).unwrap();
    let refused = run(&root, &args, 1);
    assert_eq!(refused["error"]["message"], "request exceeds 1 MiB");
    assert_eq!(fs::read(&request).unwrap(), bytes);
    let entries = fs::read_dir(temp.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    assert_eq!(entries, ["batch.yaml"]);
}

#[test]
fn markdown_conflict_keeps_verified_prefix_and_stops_the_suffix() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("library");
    let records = root.join("resources/records");
    fs::create_dir_all(&records).unwrap();
    fs::write(
        records.join("collection.md"),
        "---\nschemaVersion: 1\nkind: collection\nid: root\ntitle: Root\n---\n",
    )
    .unwrap();
    let cards = ["A", "B", "C"].map(|id| {
        let path = records.join(format!("{id}.md"));
        let original = format!(
            "---\nschemaVersion: 1\nkind: resource\nid: {id}\ntitle: {id}\ncollection: root\ntags: [original]\nversions:\n  - id: v1\n    files: [{{id: main, role: primary, sha256: null, locations: [], gap: synthetic}}]\n    members: []\n---\nNotes for {id}.\n"
        );
        fs::write(&path, &original).unwrap();
        (path, original)
    });
    run(&root, &["maintenance", "rebuild-index", "--apply"], 0);
    let request = temp.path().join("batch.yaml");
    fs::write(
        &request,
        "library_id: fixture\noperations:\n  - {action: metadata-update, id: A, expected: {tags: [original]}, set: {tags: [changed-a]}}\n  - {action: metadata-update, id: B, expected: {tags: [outdated]}, set: {tags: [changed-b]}}\n  - {action: metadata-update, id: C, expected: {tags: [original]}, set: {tags: [changed-c]}}\n",
    )
    .unwrap();
    let stopped = run(
        &root,
        &[
            "batch",
            "--request-file",
            request.to_str().unwrap(),
            "--library-id",
            "fixture",
            "--apply",
        ],
        1,
    );
    assert_eq!(stopped["error"]["code"], "batch-stopped");
    let operations = stopped["result"]["operations"].as_array().unwrap();
    let statuses: Vec<_> = operations
        .iter()
        .map(|operation| operation["status"].as_str().unwrap())
        .collect();
    assert_eq!(statuses, ["applied", "not-applied", "not-executed"]);
    assert!(
        operations[1]["reason"]
            .as_str()
            .unwrap()
            .contains("expected tags do not match"),
        "{stopped}"
    );

    // Observe actual library state with fresh processes, not only the report.
    assert_eq!(
        run(&root, &["show", "--tag", "changed-a"], 0)["result"]["total"],
        1
    );
    let observed = run(&root, &["show", "A"], 0);
    assert_eq!(observed["result"]["record"]["tags"], json!(["changed-a"]));
    run(&root, &["maintenance", "check-index"], 0);
    for (path, original) in &cards[1..] {
        assert_eq!(fs::read(path).unwrap(), original.as_bytes(), "{path:?}");
    }

    fs::write(
        &request,
        "library_id: fixture
operations:
  - {action: metadata-update, id: C, expected: {tags: [original]}, set: {tags: [changed-c]}}
",
    )
    .unwrap();
    run(
        &root,
        &[
            "batch",
            "--request-file",
            request.to_str().unwrap(),
            "--library-id",
            "fixture",
            "--apply",
        ],
        0,
    );
    let observed = run(&root, &["show", "C"], 0);
    assert_eq!(observed["result"]["record"]["tags"], json!(["changed-c"]));
}
