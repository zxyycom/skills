//! The shipping binary must not consult an Eagle library during static review.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn static_check(request: &Path, library: &Path, code: i32) -> Value {
    // A missing library prevents opening the official transport even if the
    // static command regresses and starts trying to bind its target.
    let out = Command::new(env!("CARGO_BIN_EXE_resource-records"))
        .args(["--json", "--adapter", "eagle", "--library"])
        .arg(library)
        .args(["--library-id", "demo", "batch", "--request-file"])
        .arg(request)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    let response: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(response["ok"], code == 0, "{response}");
    assert!(!library.exists());
    response
}

#[test]
fn static_review_pins_submitted_bytes_without_inventing_successor_bindings() {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("absent.library");
    let request = dir.path().join("request.yaml");
    let media = dir.path().join("media");
    fs::create_dir(&media).unwrap();
    fs::write(media.join("base.bin"), b"abc").unwrap();
    fs::write(media.join("front.bin"), b"hello").unwrap();
    let check = |op: &str| {
        fs::write(
            &request,
            format!("library_id: demo\npath_root: media\noperations:\n  - {{{op}}}\n"),
        )
        .unwrap();
        static_check(&request, &library, 0)["result"]["operations"][0].clone()
    };
    let explicit = check("action: register, ref: '42@v1', title: Original, source: base.bin");
    assert_eq!(explicit["ref"], "42@v1");
    assert_eq!(
        explicit["sha256"],
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let reuse =
        check("action: register, request_id: reuse, successor_of: '42@v1', set: {tags: []}");
    assert_eq!(reuse["action"], "register");
    for field in ["ref", "source", "sha256"] {
        assert!(reuse.get(field).is_none(), "{reuse}");
    }
    fs::write(
        &request,
        include_str!("fixtures/successor-static-review.yaml"),
    )
    .unwrap();
    let response = static_check(&request, &library, 0);
    let result = &response["result"];
    assert_eq!(result["status"], "static-passed");
    assert_eq!(result["libraryId"], "demo");
    assert!(result.get("planDigest").is_none());
    let ops = result["operations"].as_array().unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0]["action"], "register");
    assert!(ops[0].get("ref").is_none());
    assert_eq!(
        ops[0]["sha256"],
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );
    fs::write(media.join("front.bin"), b"changed").unwrap();
    let error = static_check(&request, &library, 1);
    assert_eq!(error["error"]["code"], "resource-error");
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("operation 1: expected_sha256 mismatch"),
        "{error}"
    );
}
