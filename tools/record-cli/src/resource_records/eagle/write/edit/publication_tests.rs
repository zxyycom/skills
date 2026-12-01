//! Real batch preview/apply with fresh adapters against one private fixed index.
use super::*;
use crate::resource_records::batch::{self, Request, Target};
#[path = "publication_fixture.rs"]
mod fixture;
use fixture::Fixture;

#[path = "audit_tests.rs"]
mod audit;

const AUTO: &str = "library_id: fixture\noperations:\n  - {action: register, target_id: auto, request_id: seed-one, title: First, source: unique-file-name.png}\n";
const RENAME: &str = "library_id: fixture\noperations:\n  - {action: register, request_id: rename-one, successor_of: '1@v1', set: {title: Second}, make_current: true}\n";

fn run(f: &Fixture, yaml: &str, digest: Option<&str>) -> Result<Value, String> {
    let target = Target {
        library_id: "fixture".into(),
        library_path: f.probe.borrow().path.clone(),
    };
    let path = f.tmp.path().join("request.yaml");
    let request = Request::parse(yaml)?;
    let mut adapter = f.reopen_fixed();
    if let Some(expected) = digest {
        return serde_json::to_value(batch::apply_checked(
            &request,
            &path,
            &target,
            &mut adapter,
            Some(expected),
        )?)
        .map_err(|e| e.to_string());
    }
    batch::preview(&request, &path, &target, &mut adapter)
}

#[test]
fn unknown_import_reconciles_original_digest_without_a_second_add() {
    let f = Fixture::new();
    let preview = run(&f, AUTO, None).unwrap();
    let digest = preview["planDigest"].as_str().unwrap();
    assert_eq!(preview["summary"]["ref"], "1@v1");
    f.probe.borrow_mut().fail_add_receipt = true;
    let stopped = run(&f, AUTO, Some(digest)).unwrap();
    assert_eq!(stopped["operations"][0]["status"], "unknown", "{stopped}");
    assert_eq!(f.probe.borrow().adds, 1);
    let current = f.reopen_fixed().load().unwrap();
    assert_eq!(current.manifest["idHighWater"], 0);
    assert!(current.manifest["resources"].as_array().unwrap().is_empty());
    f.probe.borrow_mut().fail_add_receipt = false;
    let again = run(&f, AUTO, Some(digest)).unwrap();
    assert_eq!(again["status"], "applied", "{again}");
    assert_eq!(f.probe.borrow().adds, 1);
    let rename = run(&f, RENAME, None).unwrap();
    let result = run(&f, RENAME, Some(rename["planDigest"].as_str().unwrap())).unwrap();
    assert_eq!(result["status"], "applied", "{result}");
    let replacements = f.probe.borrow().replacements;
    let replay = run(&f, AUTO, Some(digest)).unwrap();
    assert_eq!(replay["status"], "applied", "{replay}");
    let m = f.reopen_fixed().load().unwrap().manifest;
    assert_eq!(m["resources"][0]["versions"].as_array().unwrap().len(), 2);
    assert_eq!(m["idHighWater"], 1);
    assert_eq!(m["currentByLineage"]["1"], "1@v2");
    assert_eq!(
        m["resources"][0]["versions"][1]["file"]["originRef"],
        "1@v1"
    );
    assert_eq!(
        m["resources"][0]["versions"][0]["snapshot"]["title"],
        "First"
    );
    assert_eq!(
        m["resources"][0]["versions"][1]["snapshot"]["title"],
        "Second"
    );
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        (1, replacements)
    );
}

#[test]
fn unknown_invisible_add_is_not_proof_of_non_application() {
    let f = Fixture::new();
    let digest = run(&f, AUTO, None).unwrap()["planDigest"]
        .as_str()
        .unwrap()
        .to_owned();
    f.probe.borrow_mut().fail_before_add = true;
    let first = run(&f, AUTO, Some(&digest)).unwrap();
    assert_eq!(first["operations"][0]["status"], "unknown");
    f.probe.borrow_mut().fail_before_add = false;
    let error = run(&f, AUTO, None).unwrap_err();
    assert!(error.contains("IMPORT_UNCONFIRMED"), "{error}");
    let overlapping = "library_id: fixture\noperations:\n  - {action: register, ref: '73@v1', source: unique-file-name.png, title: Other}\n";
    assert!(
        run(&f, overlapping, None)
            .unwrap_err()
            .contains("IMPORT_UNCONFIRMED")
    );
    assert_eq!(f.probe.borrow().adds, 1);
    assert_eq!(f.reopen_fixed().load().unwrap().manifest["idHighWater"], 0);
}

#[test]
fn published_display_retry_performs_no_second_index_or_original_write() {
    let f = Fixture::new();
    let digest = run(&f, AUTO, None).unwrap()["planDigest"]
        .as_str()
        .unwrap()
        .to_owned();
    f.probe.borrow_mut().fail_display = true;
    let first = run(&f, AUTO, Some(&digest)).unwrap();
    assert_eq!(
        first["operations"][0]["evidence"]["indexPublished"], true,
        "{first}"
    );
    assert_eq!(
        first["operations"][0]["evidence"]["displayPending"],
        "CARD-1"
    );
    let writes = f.probe.borrow().replacements;
    f.probe.borrow_mut().fail_display = false;
    assert_eq!(run(&f, AUTO, Some(&digest)).unwrap()["status"], "applied");
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (1, writes));
    assert_eq!(p.items[1]["name"], "First");
}

#[test]
fn replay_binds_declared_relative_root_without_binding_host_paths() {
    let f = Fixture::new();
    let write_source = |f: &Fixture, root: &str| {
        let dir = f.tmp.path().join(root);
        fs::create_dir(&dir).unwrap();
        fs::write(
            dir.join("unique-file-name.png"),
            b"same bytes in both approved directories",
        )
        .unwrap();
    };
    write_source(&f, "a");
    write_source(&f, "b");
    let request =
        |root: &str| AUTO.replace("operations:", &format!("path_root: {root}\noperations:"));
    let a = request("a");
    let b = request("b");
    let digest = run(&f, &a, None).unwrap()["planDigest"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(run(&f, &a, Some(&digest)).unwrap()["status"], "applied");
    let writes = f.probe.borrow().replacements;
    let assert_conflict = |request: &str| {
        let denied = run(&f, request, Some(&digest)).unwrap();
        assert_eq!(denied["operations"][0]["status"], "not-applied", "{denied}");
        assert!(
            denied["operations"][0]["reason"]
                .as_str()
                .unwrap()
                .contains("REQUEST_CONFLICT"),
            "{denied}"
        );
    };
    assert_conflict(&b);
    assert_conflict(&a.replace("title: First", "title: Other"));
    fs::write(
        f.tmp.path().join("a/unique-file-name.png"),
        b"changed bytes",
    )
    .unwrap();
    assert_conflict(&a);
    assert_eq!(
        (f.probe.borrow().adds, f.probe.borrow().replacements),
        (1, writes)
    );
    let copy = f.copy_library();
    drop(f);
    write_source(&copy, "a");
    assert_eq!(run(&copy, &a, Some(&digest)).unwrap()["status"], "applied");
    assert_eq!(
        (copy.probe.borrow().adds, copy.probe.borrow().replacements),
        (0, 0)
    );
}

#[test]
fn legacy_number_display_is_repaired_without_new_version_or_new_original() {
    let f = Fixture::new();
    let root = f.probe.borrow().path.clone();
    let bytes = b"established original";
    let digest = sha(bytes);
    let original = root.join("original.png");
    fs::write(&original, bytes).unwrap();
    let note = json!({"format":OBJECT_TAG,"libraryId":"fixture","ref":"42@v1","sha256":digest,"key":"recorded-key"});
    f.probe.borrow_mut().items.push(json!({"id":"CARD","name":"42","isDeleted":false,"tags":[OBJECT_TAG],"filePath":original,"annotation":note.to_string()}));
    let raw=json!({"itemId":"FIXED","parent":null,"manifest":{"schemaVersion":1,"libraryId":"fixture","resources":[{"id":"42","title":"Correct title","versions":[{"id":"v1","file":{"ref":"42@v1","objectId":"CARD","registrationKey":"recorded-key","sha256":digest}}]}],"relations":[]}}).to_string();
    fs::write(
        root.join("index.json"),
        format!(
            r#"{{"format":"resource-records-fixed-index-v1","sha256":"{}","payload":{raw}}}"#,
            sha(raw.as_bytes())
        ),
    )
    .unwrap();
    let fix = "library_id: fixture\noperations:\n  - {action: metadata-update, ref: '42@v1', expected: {title: 'Correct title'}, set: {title: 'Correct title'}}\n";
    let preview = run(&f, fix, None).unwrap();
    let id = preview["planDigest"].as_str().unwrap();
    assert_eq!(
        preview["summary"]["cards"][0],
        json!({"itemId":"CARD","expectedTitle":"42","targetTitle":"Correct title"})
    );
    f.probe.borrow_mut().items[1]["name"] = json!("manually changed");
    assert_eq!(
        run(&f, fix, Some(id)).unwrap()["operations"][0]["status"],
        "not-applied"
    );
    assert_eq!(f.probe.borrow().replacements, 0);
    f.probe.borrow_mut().items[1]["name"] = json!("42");
    assert_eq!(run(&f, fix, Some(id)).unwrap()["status"], "applied");
    let m = f.reopen_fixed().load().unwrap().manifest;
    assert_eq!(m["resources"][0]["versions"].as_array().unwrap().len(), 1);
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (0, 1));
    assert_eq!(p.items[1]["name"], "Correct title");
    let shown: Value = serde_json::from_str(p.items[1]["annotation"].as_str().unwrap()).unwrap();
    assert_eq!(shown["key"], "recorded-key");
    assert_eq!(shown["versions"][0]["snapshotBasis"], "legacy-record");
    assert!(shown.get("filename").is_none());
    assert_eq!(fs::read(original).unwrap(), bytes);
}

fn submit(f: &Fixture, q: &str) -> Value {
    let preview = run(f, q, None).unwrap();
    let applied = run(f, q, Some(preview["planDigest"].as_str().unwrap())).unwrap();
    assert_eq!(applied["status"], "applied", "{applied}");
    preview
}

const CHANGE: &str = "library_id: fixture\noperations:\n  - {action: register, request_id: mapped, successor_of: '1@v1', target_id: '73', source: new.png, set: {title: New}, make_current: true}\n";

fn base_for_replacement() -> Fixture {
    let f = Fixture::new();
    submit(&f, AUTO);
    fs::write(f.tmp.path().join("new.png"), b"replacement").unwrap();
    f
}

#[test]
fn changed_base_or_occupied_id_rejects_preview_before_import_or_card_edit() {
    let correction = "library_id: fixture\noperations:\n  - {action: metadata-update, ref: '1@v1', expected: {title: First}, set: {title: Corrected}}\n";
    let competitor = CHANGE
        .replace("request_id: mapped", "request_id: other")
        .replace("source: new.png, ", "");
    for (intervening, reason) in [
        (correction, "plan digest changed"),
        (competitor.as_str(), "ID_CONFLICT"),
    ] {
        let f = base_for_replacement();
        let preview = run(&f, CHANGE, None).unwrap();
        submit(&f, intervening);
        let state = || {
            let p = f.probe.borrow();
            (
                p.adds,
                p.replacements,
                p.items.clone(),
                fs::read(p.path.join("index.json")).unwrap(),
            )
        };
        let before = state();
        let stale = run(&f, CHANGE, Some(preview["planDigest"].as_str().unwrap())).unwrap();
        assert_eq!(stale["operations"][0]["status"], "not-applied", "{stale}");
        assert!(
            stale["operations"][0]["reason"]
                .as_str()
                .unwrap()
                .contains(reason),
            "{stale}"
        );
        assert_eq!(state(), before);
    }
}

fn library_with_frozen_history() -> Fixture {
    let f = base_for_replacement();
    submit(&f, CHANGE);
    submit(
        &f,
        "library_id: fixture\noperations:\n  - {action: pack-create, ref: 'pack@v1', title: Frozen, members: [{id: z, target: '73@v2'}, {id: a, target: '1@v1'}]}",
    );
    // CHANGE published the cross-ID replacement. Carry all four bindings through
    // one cold copy; the frozen pack must not follow 73 when its bytes change.
    fs::write(f.tmp.path().join("last.png"), b"last original").unwrap();
    for (parent, fields, target) in [
        ("73@v2", "source: last.png", "73@v3"),
        ("73@v3", "target_id: '8'", "8@v4"),
        ("8@v4", "set: {title: Final}", "8@v5"),
    ] {
        let q = format!(
            "library_id: fixture\noperations:\n  - {{action: register, request_id: 'from-{parent}', successor_of: '{parent}', {fields}, make_current: true}}"
        );
        assert_eq!(submit(&f, &q)["summary"]["ref"], target);
    }
    assert_eq!(f.probe.borrow().adds, 3);
    f
}

#[test]
fn copied_library_publishes_next_id_without_rebinding_old_originals() {
    use crate::resource_records::projection::ReadAdapter;
    let copy = library_with_frozen_history().copy_library();
    fs::write(copy.tmp.path().join("third.png"), b"after copy").unwrap();
    let next = AUTO
        .replace("seed-one", "seed-two")
        .replace("unique-file-name.png", "third.png");
    assert_eq!(submit(&copy, &next)["summary"]["ref"], "74@v1");
    let e = copy.reopen_fixed();
    let state = e.current().unwrap();
    assert!(state.edges.iter().any(|edge| edge.kind == "version-parent"
        && edge.from == "73@v2"
        && edge.to.as_deref() == Some("1@v1")));
    for (endpoint, bytes) in [
        ("1@v1", &b"durable input"[..]),
        ("73@v2", &b"replacement"[..]),
        ("73@v3", &b"last original"[..]),
        ("8@v4", &b"last original"[..]),
        ("8@v5", &b"last original"[..]),
        ("74@v1", &b"after copy"[..]),
    ] {
        copy.assert_fetch_bytes(endpoint, bytes);
    }
    let m = e.load().unwrap().manifest;
    assert_frozen_selection(&state);
    assert_eq!(m["currentByLineage"]["1"], "8@v5");
    assert_eq!(m["idHighWater"], 74);
    assert_eq!(m["currentByLineage"]["74"], "74@v1");
    assert_eq!(state.version_index.versions["1@v1"].snapshot.title, "First");
    assert_eq!(copy.probe.borrow().adds, 1);
}

fn assert_frozen_selection(state: &crate::resource_records::projection::Snapshot) {
    let members = &state.record("pack").unwrap().versions[0].members;
    assert_eq!(members.len(), 2);
    for (member, (id, endpoint, bytes)) in members.iter().zip([
        ("z", "73@v2", &b"replacement"[..]),
        ("a", "1@v1", &b"durable input"[..]),
    ]) {
        assert_eq!(member.id, id);
        let crate::resource_records::projection::MemberTarget::Alias {
            reference, sha256, ..
        } = &member.target
        else {
            panic!("frozen member {id} lost its selected version");
        };
        assert_eq!(reference, endpoint);
        assert_eq!(sha256.as_ref(), Some(&sha(bytes)));
    }
}
