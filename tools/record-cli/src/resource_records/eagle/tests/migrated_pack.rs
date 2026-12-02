//! The migration emits owners and frozen aliases in one fixed manifest version.

use super::*;

const LOCKED_BYTES: &[u8] = b"external frozen original";
const OWNED_BYTES: &[u8] = b"this version owns these bytes";

pub(super) fn manifest() -> Value {
    json!({
        "schemaVersion":1,"libraryId":"fixture",
        "resources":[
            {"id":"P","title":"Mixed image pack","versions":[{"id":"v4",
                "file":{"ref":"P@v4","objectId":"PRIMARY","sha256":"a".repeat(64),
                    "registrationKey":"primary"},
                "members":[{"id":"owned","ref":"P@v4#owned","objectId":"OWNED",
                    "sha256":sha(OWNED_BYTES),"registrationKey":"owned"}],
                "pack":[{"id":"borrowed","target":"R@v2#main","sha256":sha(LOCKED_BYTES),"role":"reference"},
                    {"id":"own-copy","target":"P@v4#owned","sha256":sha(OWNED_BYTES)}]
            }]},
            {"id":"R","title":"Origin resource","versions":[{"id":"v2",
                "file":{"ref":"R@v2#main","objectId":"LOCKED","itemId":"LOCKED","sha256":sha(LOCKED_BYTES),
                    "registrationKey":"locked"}
            }]}
        ],
        "relations":[]
    })
}

#[test]
fn migrated_mixed_pack_detail_trace_and_fetch_keep_exact_original_identity() {
    let f = Fixture::new();
    f.fixed(&write::migration_baseline(&manifest()).unwrap());
    add_original(&f, "LOCKED", LOCKED_BYTES);
    add_original(&f, "OWNED", OWNED_BYTES);
    let eagle = f.reopen_fixed();
    let show = eagle_query_probe(&eagle, &["show", "P@v4/borrowed"]).unwrap();
    assert_eq!(show["selected"]["ref"], "P@v4/borrowed");
    assert_eq!(
        show["references"][0]["members"],
        json!(["P@v4/main", "P@v4/owned", "P@v4/borrowed", "P@v4/own-copy"])
    );
    let version = &show["resource"]["versions"][0];
    assert_eq!(
        version["pack"],
        manifest()["resources"][0]["versions"][0]["pack"]
    );
    assert_eq!(version["file"]["sha256"], "a".repeat(64));
    assert_eq!(version["members"][0]["sha256"], sha(OWNED_BYTES));
    assert!(version["members"][0].get("objectId").is_none());

    let trace = eagle_query_probe(
        &eagle,
        &["trace", "P@v4", "--include-members", "--type", "member"],
    )
    .unwrap();
    let edges = trace["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 2);
    assert!(edges.iter().any(|e| e["from"] == "P@v4/borrowed"
        && e["to"] == "R@v2/main"
        && e["role"] == "reference"));
    assert!(
        edges
            .iter()
            .any(|e| e["from"] == "P@v4/own-copy" && e["to"] == "P@v4/owned")
    );

    for (member, bytes) in [("P@v4/borrowed", LOCKED_BYTES), ("P@v4/owned", OWNED_BYTES)] {
        let received = fetch(&f, &eagle, member).unwrap();
        assert_eq!(received["ref"], member);
        assert_eq!(received["sha256"], sha(bytes));
        assert_eq!(fs::read(received["path"].as_str().unwrap()).unwrap(), bytes);
    }
    assert!(
        fetch(&f, &eagle, "P@v4")
            .unwrap_err()
            .contains("no single-file original")
    );
    // Use a cold cache to prove changed physical bytes cannot be published.
    let path = f.probe.borrow().path.join("LOCKED.png");
    fs::write(path, b"changed after migration").unwrap();
    assert!(
        fetch_in(&eagle, "P@v4/borrowed", &f.tmp.path().join("cold"))
            .unwrap_err()
            .contains("original SHA-256 mismatch")
    );
}

fn add_original(f: &Fixture, id: &str, bytes: &[u8]) {
    let mut p = f.probe.borrow_mut();
    let path = p.path.join(format!("{id}.png"));
    fs::write(&path, bytes).unwrap();
    p.items
        .push(json!({"id":id,"tags":[],"filePath":path,"noThumbnail":true}));
}

fn fetch(f: &Fixture, eagle: &Eagle, exact: &str) -> Result<Value, String> {
    fetch_in(eagle, exact, &f.tmp.path().join("fetched"))
}

fn fetch_in(eagle: &Eagle, exact: &str, cache: &Path) -> Result<Value, String> {
    eagle_query_probe(
        eagle,
        &["fetch", exact, "--cache-dir", cache.to_str().unwrap()],
    )
}

#[test]
fn current_rejects_mixed_pack_alias_collisions_cycles_bad_types_and_digests() {
    // The malformed snapshots have valid envelopes: failure must be semantic.
    for (field, change, reason) in [
        ("id", json!("owned"), "duplicate or reserved member ID"),
        ("id", json!("main"), "duplicate or reserved member ID"),
        ("id", json!("own-copy"), "duplicate or reserved member ID"),
        ("target", json!("P@v4/borrowed"), "direct original"),
        ("target", json!("R@v2/missing"), "direct original"),
        ("target", json!("R@v3/main"), "direct original"),
        ("target", json!(8), "missing/invalid target"),
        ("sha256", json!("a".repeat(64)), "fingerprint"),
        ("sha256", json!("not-a-sha256"), "invalid pack fingerprint"),
        ("objectId", json!("LOCKED"), "cannot also own an original"),
        ("role", json!([]), "invalid role"),
    ] {
        assert_rejected_field("/resources/0/versions/0/pack/0", field, change, reason);
    }
    let main = "/resources/0/versions/0/file";
    let invalid_main = "invalid object identity for P@v4";
    for (file, field, change, reason) in [
        (
            main,
            "target",
            json!("R@v2/main"),
            "owned original P@v4 cannot also be an alias",
        ),
        (main, "itemId", json!("DIFFERENT"), invalid_main),
        (main, "objectId", json!("not a locator"), invalid_main),
        (main, "sha256", json!("invalid"), invalid_main),
        (
            main,
            "registrationKey",
            Value::Null,
            "missing/invalid registrationKey",
        ),
        (
            "/resources/0/versions/0/members/0",
            "ref",
            json!("P@v4#not-owned"),
            "invalid object identity for P@v4/owned",
        ),
        (
            main,
            "objectId",
            json!("LOCKED"),
            "conflicting fingerprints for LOCKED",
        ),
    ] {
        assert_rejected_field(file, field, change, reason);
    }
}

fn assert_rejected_field(slot: &str, field: &str, change: Value, reason: &str) {
    let f = Fixture::new();
    let mut malformed = write::migration_baseline(&manifest()).unwrap();
    malformed.pointer_mut(slot).unwrap()[field] = change;
    f.fixed(&malformed);
    let error = eagle_query_probe(&f.reopen_fixed(), &["show"]).unwrap_err();
    assert!(error.contains(reason), "{slot}/{field}: {error}");
    assert!(!f.tmp.path().join("stable-cache").exists());
}

#[test]
fn alias_only_pack_create_cannot_replay_over_a_migrated_mixed_version() {
    let stored = manifest();
    let resources = stored["resources"].clone();
    let f = Fixture::writable_fixed(resources);
    let op = serde_json::from_value(json!({
        "action":"pack-create","ref":"P@v4",
        "members":[{"id":"borrowed","target":"R@v2#main"},{"id":"own-copy","target":"P@v4#owned"}]
    }))
    .unwrap();
    let error = f
        .reopen_fixed()
        .prepare(&op, None)
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("existing pack or version cannot be changed"),
        "{error}"
    );
    assert_eq!(f.probe.borrow().replacements, 0);
}
