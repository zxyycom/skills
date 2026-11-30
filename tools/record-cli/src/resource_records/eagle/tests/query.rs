//! Eagle write-to-query regressions.

use super::*;

fn register(reference: &str, filename: &str) -> Operation {
    serde_json::from_value(json!({"action":"register","ref":reference,"source":filename})).unwrap()
}

#[test]
fn existing_version_without_a_member_declaration_cannot_be_extended() {
    let f = Fixture::new();
    f.add_legacy(
        None,
        &json!({"schemaVersion":1,"libraryId":"fixture",
            "resources":[{"id":"R","versions":[{"id":"v1"}]}],"relations":[]}),
    );
    let mut adapter = f.reopen();
    adapter.initialize_current_index(true).unwrap();
    let revision = adapter.current().unwrap().revision;
    let source = f.source();
    let existing = register("R@v1/mask", "unique-file-name.png");
    let before = {
        let p = f.probe.borrow();
        (p.adds, p.updates, p.items.clone())
    };

    let error = adapter.prepare(&existing, Some(&source)).unwrap_err();
    assert!(error.contains("PRECONDITION_FAILED"), "{error}");
    assert!(error.contains("member"), "{error}");
    {
        let p = f.probe.borrow();
        assert_eq!(
            (p.adds, p.updates, &p.items),
            (before.0, before.1, &before.2)
        );
    }
    assert_eq!(f.reopen().current().unwrap().revision, revision);

    let fresh = register("R@v2/mask", "unique-file-name.png");
    let plan = adapter.prepare(&fresh, Some(&source)).unwrap();
    adapter.commit(&fresh, &plan).unwrap();
    let observed = f.reopen().current().unwrap();
    let record = observed.record("R").unwrap();
    assert!(
        record
            .versions
            .iter()
            .find(|v| v.id == "v1")
            .unwrap()
            .members
            .is_empty()
    );
    let v2 = record.versions.iter().find(|v| v.id == "v2").unwrap();
    assert_eq!(v2.members.len(), 1);
    assert_eq!(v2.members[0].id, "mask");
}

#[test]
fn member_filename_hit_is_exact_even_when_main_and_member_bytes_match() {
    let f = Fixture::new();
    let mut adapter = f.reopen();
    adapter.initialize_current_index(true).unwrap();
    let main = f.source();
    let mask_path = main.path.with_file_name("matte-only.png");
    fs::copy(&main.path, &mask_path).unwrap();
    let mask = Source {
        path: mask_path,
        sha256: main.sha256.clone(),
    };
    for (reference, filename, source) in [
        ("R@v1", "unique-file-name.png", &main),
        ("R@v1/mask", "matte-only.png", &mask),
    ] {
        let op = register(reference, filename);
        let plan = adapter.prepare(&op, Some(source)).unwrap();
        adapter.commit(&op, &plan).unwrap();
    }
    let fresh = f.reopen();
    let observed = fresh.current().unwrap();
    let version = &observed.record("R").unwrap().versions[0];
    let MemberTarget::Object(member) = &version.members[0].target else {
        panic!("a separately registered member must own its original");
    };
    assert_ne!(member.locator, version.file.as_ref().unwrap().locator);
    for (probe, reference) in [
        ("unique-file-name.png", "R@v1/main"),
        ("MATTE-ONLY.png", "R@v1/mask"),
    ] {
        let result = show_probe(&fresh, probe).unwrap();
        assert_eq!(result["total"], 1, "{result}");
        assert_eq!(result["hits"].as_array().unwrap().len(), 1, "{result}");
        assert_eq!(result["hits"][0]["ref"], reference, "{result}");
        assert_eq!(result["hits"][0]["fields"], json!(["filename"]), "{result}");
    }
}

fn pack(reference: &str) -> Operation {
    serde_json::from_value(json!({
        "action":"pack-create","ref":reference,"members":[
            {"id":"mask-first","target":"R@v1#mask"},
            {"id":"main-second","target":"R@v1/main"},
            {"id":"whole-third","target":"R@v1"}
        ]
    }))
    .unwrap()
}

fn frozen_pack_fixture() -> (Fixture, Source) {
    let f = Fixture::new();
    let mut adapter = f.reopen();
    adapter.initialize_current_index(true).unwrap();
    let source = f.source();
    for reference in ["R@v1", "R@v1/mask"] {
        let op = register(reference, "unique-file-name.png");
        let plan = adapter.prepare(&op, Some(&source)).unwrap();
        adapter.commit(&op, &plan).unwrap();
    }
    let op = pack("P@v1");
    let plan = adapter.prepare(&op, None).unwrap();
    adapter.commit(&op, &plan).unwrap();
    (f, source)
}

#[test]
fn frozen_pack_preserves_member_order_and_verifies_target_originals() {
    let (f, source) = frozen_pack_fixture();
    let mut next = f.reopen();
    let current = next.current().unwrap();
    let members = &current.record("P").unwrap().versions[0].members;
    assert_eq!(members.len(), 3);
    for (member, (expected_id, expected_target)) in members.iter().zip([
        ("mask-first", "R@v1/mask"),
        ("main-second", "R@v1/main"),
        ("whole-third", "R@v1"),
    ]) {
        assert_eq!(member.id, expected_id);
        match &member.target {
            MemberTarget::Alias { reference, sha256 } => {
                assert_eq!(reference, expected_target);
                assert_eq!(sha256.as_deref(), Some(source.sha256.as_str()));
            }
            MemberTarget::Object(_) => panic!("expected frozen target alias"),
        }
    }
    let base = current.record("R").unwrap().versions[0]
        .file
        .as_ref()
        .unwrap();
    let p = f.probe.borrow();
    let writes = (p.adds, p.updates);
    let item = p
        .items
        .iter()
        .find(|item| item["id"] == base.locator)
        .unwrap();
    fs::write(item["filePath"].as_str().unwrap(), b"tampered pack target").unwrap();
    drop(p);
    assert!(
        next.prepare(&pack("P@v2"), None)
            .unwrap_err()
            .contains("FINGERPRINT_MISMATCH")
    );
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.updates), writes);
}

#[test]
fn published_pack_projects_a_distinct_member_edge_for_each_alias() {
    let (f, _) = frozen_pack_fixture();
    let observed = f.reopen().current().unwrap();
    let mut member_edges: Vec<_> = observed
        .edges
        .iter()
        .filter(|edge| edge.kind == "member")
        .map(|edge| (edge.from.as_str(), edge.to.as_deref()))
        .collect();
    member_edges.sort_unstable();
    assert_eq!(
        member_edges,
        [
            ("P@v1/main-second", Some("R@v1/main")),
            ("P@v1/mask-first", Some("R@v1/mask")),
            ("P@v1/whole-third", Some("R@v1")),
        ]
    );
}

#[test]
fn replaying_a_frozen_pack_accepts_separator_aliases_but_not_changed_targets_or_order() {
    let (f, _) = frozen_pack_fixture();
    let mut next = f.reopen();
    let before = next.current().unwrap().revision;
    let mut same = pack("P@v1");
    let Operation::PackCreate { members, .. } = &mut same else {
        unreachable!();
    };
    members[0].target = "R@v1/mask".into();
    members[1].target = "R@v1#main".into();
    let plan = next.prepare(&same, None).unwrap();
    next.commit(&same, &plan).unwrap();
    assert_eq!(next.read_back(&same, &plan).status, ItemStatus::Applied);
    assert_eq!(f.reopen().current().unwrap().revision, before);

    for change_order in [false, true] {
        let mut changed = pack("P@v1");
        let Operation::PackCreate { members, .. } = &mut changed else {
            unreachable!();
        };
        if change_order {
            members.swap(0, 1);
        } else {
            // The same original and digest do not make the whole version
            // interchangeable with the explicitly requested primary member.
            members[1].target = "R@v1".into();
        }
        let error = next.prepare(&changed, None).unwrap_err();
        assert!(
            error.contains("existing pack or version cannot be changed"),
            "{error}"
        );
    }
    assert_eq!(f.reopen().current().unwrap().revision, before);
}

#[test]
fn stored_edges_and_frozen_members_keep_an_explicit_main_endpoint() {
    let digest = "a".repeat(64);
    let manifest = json!({
        "resources": [
            {"id":"R","versions":[{"id":"v1",
                "file":{"ref":"R@v1","objectId":"ORIGINAL","sha256":digest,"registrationKey":"main"},
                "members":[{"id":"mask","ref":"R@v1#mask","objectId":"MASK",
                    "sha256":"b".repeat(64),"registrationKey":"mask"}]
            }]},
            {"id":"P","versions":[{"id":"v1","pack":[{"id":"frame","target":"R@v1#main","sha256":digest}]}]}
        ],
        "relations": [
            {"id":"from-main","from":"R@v1#main","to":"R@v1/mask","type":"reference"},
            {"id":"to-main","from":"R@v1/mask","to":"R@v1/main","type":"reference"},
            {"id":"whole","from":"R@v1","to":"R@v1/mask","type":"reference"}
        ]
    });
    let snapshot =
        super::super::projection::project_manifest(&manifest, "fixture", "test").unwrap();
    let endpoints: Vec<_> = snapshot
        .edges
        .iter()
        .map(|edge| (edge.from.as_str(), edge.to.as_deref().unwrap()))
        .collect();
    assert_eq!(
        endpoints,
        [
            ("R@v1/main", "R@v1/mask"),
            ("R@v1/mask", "R@v1/main"),
            ("R@v1", "R@v1/mask"),
            ("P@v1/frame", "R@v1/main"),
        ]
    );
}
