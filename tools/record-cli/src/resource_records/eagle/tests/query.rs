//! Eagle write-to-query regressions.

use super::*;
mod successors;

#[test]
fn show_matches_pinned_body_and_structured_fields_without_original_lookups() {
    let f = Fixture::writable_fixed(json!([
        {"id":"collection", "kind":"collection", "title":"Examples", "body":"正文独有词"},
        {"id":"clip", "title":"Shared clue", "body":"正文独有词 Shared clue",
            "tags":["shared clue"], "versions":[{"id":"v1","file":{
                "ref":"clip@v1","objectId":"UNAVAILABLE","sha256":"a".repeat(64),
                "registrationKey":"original","filename":"actual-original.mp4"
            }}]
        },
        {"id":"older","title":"Older resource","versions":[{"id":"v1"}]}
    ]));
    let adapter = f.reopen_fixed();
    let body = eagle_query_probe(&adapter, &["show", "--query", "正文独有词"]).unwrap();
    assert_eq!(body["total"], 2, "{body}");
    assert_eq!(body["coverage"], "index");
    assert_eq!(body["freshness"], "current-index");
    assert_eq!(
        body["hits"],
        json!([
            {"id":"clip","ref":"clip@v1","fields":["body"]},
            {"id":"collection","ref":"collection","fields":["body"]}
        ])
    );
    assert_eq!(
        eagle_query_probe(&adapter, &["show", "--query", "正文独有词", "--body"]).unwrap(),
        body
    );
    let combined = show_probe(&adapter, "SHARED CLUE").unwrap();
    assert_eq!(
        combined["hits"],
        json!([
            {"id":"clip","ref":"clip@v1","fields":["body","tags","title"]}
        ])
    );
    assert_eq!(
        show_probe(&adapter, "actual-original.mp4").unwrap()["hits"],
        json!([{"id":"clip","ref":"clip@v1","fields":["filename"]}])
    );
    let p = f.probe.borrow();
    assert!(!p.gets.is_empty());
    assert!(
        p.gets.iter().all(|get| get["ids"] == json!(["FIXED"])),
        "{:?}",
        p.gets
    );
}

#[test]
fn corrected_version_trace_keeps_direct_lineage_separate_from_preview_member_inputs() {
    let f = Fixture::new();
    f.fixed(&write::migration_baseline(&json!({
        "schemaVersion":1,"libraryId":"fixture",
        "resources":[
            {"id":"take","title":"Recorded take","versions":[{"id":"raw"},{"id":"corrected","members":[
                {"id":"preview-1","ref":"take@corrected#preview-1","objectId":"FRAME",
                    "sha256":"a".repeat(64),"registrationKey":"frame"}
            ]}]},
            {"id":"derived-preview","title":"Derived preview","versions":[{"id":"v1"}]}
        ],
        "relations":[
            {"id":"correction-parent","from":"take@corrected","to":"take@raw","type":"version-parent"},
            {"id":"correction-input","from":"take@corrected","to":"take@raw","type":"input","role":"footage","order":1},
            {"id":"frame-input","from":"take@corrected#preview-1","to":"take@raw","type":"input","role":"footage","order":1},
            {"id":"direct-preview","from":"derived-preview@v1","to":"take@corrected","type":"preview-of"}
        ]
    })).unwrap());
    let adapter = f.reopen_fixed();
    let trace = |args: &[&str]| eagle_query_probe(&adapter, args).unwrap();
    let ids = |result: Value| -> Vec<String> {
        result["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|edge| edge["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        ids(trace(&["trace", "take@corrected"])),
        ["correction-input", "correction-parent"]
    );
    assert_eq!(
        ids(trace(&[
            "trace",
            "take@corrected",
            "--type",
            "version-parent"
        ])),
        ["correction-parent"]
    );
    assert_eq!(
        ids(trace(&["trace", "take@corrected", "--include-members"])),
        ["correction-input", "correction-parent", "frame-input"]
    );
    assert_eq!(
        ids(trace(&[
            "trace",
            "take@corrected/preview-1",
            "--type",
            "input"
        ])),
        ["frame-input"]
    );
    let downstream = trace(&["trace", "take@corrected", "--direction", "downstream"]);
    assert_eq!(ids(downstream.clone()), ["direct-preview"]);
    assert_eq!(downstream["edges"][0]["downstreamDepth"], 1);
    assert_eq!(downstream["edges"][0]["to"], "take@corrected");
}

fn register(reference: &str, filename: &str) -> Operation {
    serde_json::from_value(json!({"action":"register","ref":reference,"source":filename})).unwrap()
}

#[test]
fn existing_version_without_a_member_declaration_cannot_be_extended() {
    let f = Fixture::writable_fixed(
        json!([{"id":"R","title":"Owned images","versions":[{"id":"v1"}]}]),
    );
    let mut adapter = f.reopen_fixed();
    let revision = adapter.current().unwrap().revision;
    let source = f.source();
    let existing = register("R@v1/mask", "unique-file-name.png");
    let before = {
        let p = f.probe.borrow();
        (p.adds, p.replacements)
    };

    let error = adapter
        .prepare(&existing, Some(&source))
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("PRECONDITION_FAILED"), "{error}");
    assert!(error.contains("member"), "{error}");
    {
        let p = f.probe.borrow();
        assert_eq!((p.adds, p.replacements), before);
    }
    assert_eq!(f.reopen_fixed().current().unwrap().revision, revision);

    let fresh = register("R@v2/mask", "unique-file-name.png");
    let plan = adapter.prepare(&fresh, Some(&source)).unwrap();
    adapter.commit(&fresh, &plan).unwrap();
    let observed = f.reopen_fixed().current().unwrap();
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
    let f = Fixture::writable_fixed(json!([]));
    let mut adapter = f.reopen_fixed();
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
        let mut op = register(reference, filename);
        if let Operation::Register { metadata, .. } = &mut op {
            metadata.title = Some("Owned images".into());
        }
        let plan = adapter.prepare(&op, Some(source)).unwrap();
        adapter.commit(&op, &plan).unwrap();
    }
    let fresh = f.reopen_fixed();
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
    let f = Fixture::writable_fixed(json!([]));
    let mut adapter = f.reopen_fixed();
    let source = f.source();
    for reference in ["R@v1", "R@v1/mask"] {
        let mut op = register(reference, "unique-file-name.png");
        if let Operation::Register { metadata, .. } = &mut op {
            metadata.title = Some("Owned images".into());
        }
        let plan = adapter.prepare(&op, Some(&source)).unwrap();
        adapter.commit(&op, &plan).unwrap();
    }
    let mut op = pack("P@v1");
    if let Operation::PackCreate { title, .. } = &mut op {
        *title = Some("Frozen images".into());
    }
    let plan = adapter.prepare(&op, None).unwrap();
    adapter.commit(&op, &plan).unwrap();
    (f, source)
}

#[test]
fn frozen_pack_preserves_member_order_and_verifies_target_originals() {
    let (f, source) = frozen_pack_fixture();
    let mut next = f.reopen_fixed();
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
            MemberTarget::Alias {
                reference, sha256, ..
            } => {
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
    let writes = (p.adds, p.replacements);
    let item = p
        .items
        .iter()
        .find(|item| item["id"] == base.locator)
        .unwrap();
    fs::write(item["filePath"].as_str().unwrap(), b"tampered pack target").unwrap();
    drop(p);
    assert!(
        next.prepare(&pack("P@v2"), None)
            .err()
            .unwrap()
            .to_string()
            .contains("FINGERPRINT_MISMATCH")
    );
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), writes);
}

#[test]
fn published_pack_projects_a_distinct_member_edge_for_each_alias() {
    let (f, _) = frozen_pack_fixture();
    let observed = f.reopen_fixed().current().unwrap();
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
    let mut next = f.reopen_fixed();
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
    assert_eq!(f.reopen_fixed().current().unwrap().revision, before);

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
        let error = next.prepare(&changed, None).err().unwrap().to_string();
        assert!(
            error.contains("existing pack or version cannot be changed"),
            "{error}"
        );
    }
    assert_eq!(f.reopen_fixed().current().unwrap().revision, before);
}

#[test]
fn stored_edges_and_frozen_members_keep_an_explicit_main_endpoint() {
    let digest = "a".repeat(64);
    let manifest = json!({
        "resources": [
            {"id":"R","title":"Owned images","versions":[{"id":"v1",
                "file":{"ref":"R@v1","objectId":"ORIGINAL","sha256":digest,"registrationKey":"main"},
                "members":[{"id":"mask","ref":"R@v1#mask","objectId":"MASK",
                    "sha256":"b".repeat(64),"registrationKey":"mask"}]
            }]},
            {"id":"P","title":"Frozen images","versions":[{"id":"v1","pack":[{"id":"frame","target":"R@v1#main","sha256":digest}]}]}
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
