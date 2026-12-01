//! Requests and library history used by the isolated batch publication tests.
use super::fixture::Fixture;
use crate::resource_records::batch::{self, Request, Target};
use serde_json::Value;
use std::fs;

pub(super) const AUTO: &str = "library_id: fixture\noperations:\n  - {action: register, target_id: auto, request_id: seed-one, title: First, source: unique-file-name.png}\n";
pub(super) const RENAME: &str = "library_id: fixture\noperations:\n  - {action: register, request_id: rename-one, successor_of: '1@v1', set: {title: Second}, make_current: true}\n";

pub(super) fn run(f: &Fixture, yaml: &str, digest: Option<&str>) -> Result<Value, String> {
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

pub(super) fn submit(f: &Fixture, q: &str) -> Value {
    let preview = run(f, q, None).unwrap();
    let applied = run(f, q, Some(preview["planDigest"].as_str().unwrap())).unwrap();
    assert_eq!(applied["status"], "applied", "{applied}");
    preview
}

pub(super) const CHANGE: &str = "library_id: fixture\noperations:\n  - {action: register, request_id: mapped, successor_of: '1@v1', target_id: '73', source: new.png, set: {title: New}, make_current: true}\n";

pub(super) fn base_for_replacement() -> Fixture {
    let f = Fixture::new();
    submit(&f, AUTO);
    fs::write(f.tmp.path().join("new.png"), b"replacement").unwrap();
    f
}

pub(super) fn library_with_frozen_history() -> Fixture {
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
