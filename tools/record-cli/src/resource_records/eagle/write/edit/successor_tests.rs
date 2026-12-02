//! Manifest invariants independent of the adapter transport.
use super::*;

fn migrated_legacy_fixture() -> Value {
    let file = |member: &str, id: &str, hash: &str| json!({"id":member,"ref":format!("42@v1#{member}"),"objectId":id,"itemId":id,"registrationKey":id,"filename":format!("{id}.png"),"sha256":hash.repeat(64)});
    let legacy = json!({"schemaVersion":1,"libraryId":"demo","resources":[{"id":"42","title":"Old","tags":["old"],"collections":["archive"],"uses":["input"],"body":"explanation","versions":[{"id":"v1","members":[file("front","F","a"),file("back","B","c")]}]}],
        "relations":[{"id":"input","from":"42@v1#front","to":"film","type":"input","terminal":true,"role":"frame","order":1}]});
    baseline(&legacy).unwrap()
}
fn next(target: Option<&str>, replacement: bool) -> Operation {
    Operation::Successor {
        path_root: None,
        request_id: "attempt".into(),
        batch_context: None,
        successor_of: "42@v1".into(),
        set: crate::resource_records::batch::Metadata {
            title: Some("New".into()),
            tags: Some(vec![]),
            collections: Some(vec!["release".into()]),
            ..Default::default()
        },
        target_id: target.map(str::to_owned),
        make_current: true,
        source: replacement.then(|| "front.png".into()),
        expected_sha256: None,
        replace_member: replacement.then(|| "front".into()),
    }
}

#[test]
fn successor_matrix_preserves_old_reference_member_order_and_actual_input() {
    let original = migrated_legacy_fixture();
    for target in [None, Some("73")] {
        for change in [false, true] {
            let path = std::env::temp_dir().join("front.png");
            let digest = "b".repeat(64);
            let result = draft(
                &original,
                &next(target, change),
                change.then_some((path.as_path(), digest.as_str())),
            )
            .unwrap();
            let m = &result.manifest;
            let id = target.unwrap_or("42");
            let text = format!("{id}@v2");
            let v = version(m, &ExactRef::parse(&text).unwrap()).unwrap();
            assert_eq!(
                v["snapshot"],
                json!({"title":"New","tags":[],"collections":["release"],"uses":["input"],"body":"explanation"})
            );
            assert_eq!(v["parent"], "42@v1");
            assert_eq!(m["relations"], original["relations"]);
            assert_eq!(m["currentByLineage"]["42"], text);
            let old = &m["resources"][0]["versions"][0];
            assert_eq!(
                old["snapshot"],
                json!({"title":"Old","tags":["old"],"collections":["archive"],"uses":["input"],"body":"explanation"})
            );
            assert_eq!(old["members"][0]["objectId"], "F");
            assert_eq!(old["members"][0]["sha256"], "a".repeat(64));
            assert_eq!(
                m["resources"][0]["versions"][0]["snapshotBasis"],
                "legacy-record"
            );
            assert_eq!(v["members"].as_array().unwrap().len(), 2);
            let back = &v["members"][1];
            assert_eq!(back["id"], "back");
            assert_eq!(back["objectId"], "B");
            assert_eq!(back["originRef"], "42@v1#back");
            assert_eq!(back["sha256"], "c".repeat(64));
            let front = &v["members"][0];
            assert_eq!(front["id"], "front");
            assert_eq!(front["ref"], format!("{text}#front"));
            if change {
                assert_eq!(front["originRef"], front["ref"]);
                assert_eq!(front["sha256"], digest);
                assert!(result.registration.is_some());
            } else {
                assert_eq!(front["objectId"], "F");
                assert_eq!(front["originRef"], "42@v1#front");
                assert_eq!(front["sha256"], "a".repeat(64));
                assert!(result.registration.is_none());
            }
        }
    }
}

#[test]
fn pack_successor_keeps_frozen_targets_order_and_default_current() {
    let pack = Operation::PackCreate {
        reference: "pack@v1".into(),
        title: Some("Pack".into()),
        members: [("z", "front"), ("a", "back")]
            .map(|(id, member)| {
                serde_json::from_value(json!({"id":id,"target":format!("42@v1/{member}")})).unwrap()
            })
            .into(),
    };
    let packed = draft(&migrated_legacy_fixture(), &pack, None)
        .unwrap()
        .manifest;
    let packed = draft(&packed, &next(Some("auto"), false), None)
        .unwrap()
        .manifest;
    assert_eq!(packed["idHighWater"], 43);
    let mut successor = next(None, false);
    if let Operation::Successor {
        successor_of,
        make_current,
        ..
    } = &mut successor
    {
        *successor_of = "pack@v1".into();
        *make_current = false;
    }
    let frozen = draft(&packed, &successor, None).unwrap().manifest;
    for reference in ["pack@v1", "pack@v2"] {
        let p = version(&frozen, &ExactRef::parse(reference).unwrap()).unwrap();
        assert_eq!(
            p["pack"],
            json!([{"id":"z","target":"42@v1#front","sha256":"a".repeat(64)},
            {"id":"a","target":"42@v1#back","sha256":"c".repeat(64)}])
        );
    }
    assert_eq!(frozen["currentByLineage"]["pack"], "pack@v1");
}

#[test]
fn correcting_old_version_uses_its_own_precondition_and_leaves_current_unchanged() {
    let base = draft(&migrated_legacy_fixture(), &next(None, false), None)
        .unwrap()
        .manifest;
    let correction = Operation::MetadataUpdateRef {
        reference: "42@v1".into(),
        expected: serde_json::from_value(json!({"title":"Old"})).unwrap(),
        set: serde_json::from_value(json!({"title":"Corrected"})).unwrap(),
    };
    let m = draft(&base, &correction, None).unwrap().manifest;
    assert_eq!(
        version(&m, &ExactRef::parse("42@v1").unwrap()).unwrap()["snapshot"]["title"],
        "Corrected"
    );
    let current = &m["resources"][0];
    assert_eq!(current["versions"].as_array().unwrap().len(), 2);
    assert_eq!(current["versions"][1], base["resources"][0]["versions"][1]);
    assert_eq!(current["title"], "New");
    assert_eq!(m["currentByLineage"]["42"], "42@v2");
    assert!(
        draft(&m, &correction, None)
            .err()
            .unwrap()
            .contains("PRECONDITION_FAILED")
    );
}

#[test]
fn legacy_register_cannot_extend_a_successor_or_reuse_its_lineage_number() {
    let m = draft(&migrated_legacy_fixture(), &next(Some("43"), false), None)
        .unwrap()
        .manifest;
    let extra: Operation = serde_json::from_value(
        json!({"action":"register","ref":"43@v2/extra","source":"other.png","metadata":{}}),
    )
    .unwrap();
    let path = std::env::temp_dir().join("other.png");
    assert!(
        draft(&m, &extra, Some((&path, &"c".repeat(64))))
            .err()
            .unwrap()
            .contains("cannot extend")
    );
    let duplicate: Operation = serde_json::from_value(
        json!({"action":"register","ref":"42@v2","source":"other.png","metadata":{}}),
    )
    .unwrap();
    assert!(
        draft(&m, &duplicate, Some((&path, &"c".repeat(64))))
            .err()
            .unwrap()
            .contains("VERSION_CONFLICT")
    );
}

#[test]
fn id_correction_never_invents_or_guesses_a_version() {
    let op = Operation::MetadataUpdate {
        id: "42".into(),
        expected: serde_json::from_value(json!({"title":"Old"})).unwrap(),
        set: serde_json::from_value(json!({"title":"Corrected"})).unwrap(),
    };
    assert!(
        draft(&migrated_legacy_fixture(), &op, None)
            .err()
            .unwrap()
            .contains("exact")
    );
    let multiple = draft(&migrated_legacy_fixture(), &next(None, false), None)
        .unwrap()
        .manifest;
    assert!(draft(&multiple, &op, None).err().unwrap().contains("exact"));
}
