use super::fixture::ReplaceFixture;
use super::*;

fn old_manifest() -> Value {
    json!({"schemaVersion":1,"libraryId":"fixture","resources":[
        {"id":"A","title":"A","versions":[{"id":"v1"}]},
        {"id":"B","title":"B","versions":[{"id":"v1"}]},
        {"id":"C","title":"C","versions":[{"id":"v1"},{"id":"v2"},{"id":"v3"}]},
        {"id":"D","title":"D","versions":[{"id":"v1"}]},
        {"id":"E","title":"E","versions":[{"id":"v1","file":{"ref":"E@v1","objectId":"ORIGINAL","registrationKey":"keep","sha256":"a".repeat(64)}},{"id":"v2"}]},
        {"id":"F","title":"F","versions":[{"id":"v2"}]},
        {"id":"S","title":"Single","versions":[{"id":"v1"}]},
        {"id":"M","title":"Multi","versions":[{"id":"v1"},{"id":"v2"}]},
        {"id":"G","title":"G","versions":[{"id":"v1"}]}
    ],"relations":[
        {"id":"p1","type":"version-parent","from":"C@v1","to":"A@v1"},
        {"id":"p2","type":"version-parent","from":"C@v2","to":"B@v1"},
        {"id":"p3","type":"version-parent","from":"D@v1","to":"A@v1"},
        {"id":"p4","type":"version-parent","from":"D@v1","to":"B@v1"},
        {"id":"within","type":"version-parent","from":"C@v3","to":"C@v2"},
        {"id":"i","type":"input","from":"D@v1","to":"C@v1","order":1},
        {"id":"normal","type":"version-parent","from":"F@v2","to":"E@v1"},
        {"id":"selection","type":"selection","from":"S@v1","to":"E@v1"},
        {"id":"input","type":"input","from":"F@v2","to":"A@v1","order":1},
        {"id":"member-parent","type":"version-parent","from":"F@v2","to":"E@v1/main"},
        {"id":"same-external-1","type":"version-parent","from":"G@v1","to":"E@v1"},
        {"id":"same-external-2","type":"version-parent","from":"G@v1","to":"E@v2"}
    ]})
}

#[test]
fn fixed_v1_requires_explicit_migration_and_preserves_exact_history() {
    let f = Fixture::new();
    let path = f.fixed(&old_manifest());
    f.probe.borrow_mut().replacement = Some(ReplaceFixture::SaveWithoutReceipt);
    let backup_bytes = fs::read(&path).unwrap();
    let prior = sha(&backup_bytes);
    let mut e = f.reopen_fixed();
    assert!(e.current().err().unwrap().contains("MIGRATION_REQUIRED"));
    for args in [&["show"][..], &["trace", "C@v1"][..]] {
        assert!(
            eagle_query_probe(&e, args)
                .unwrap_err()
                .contains("MIGRATION_REQUIRED")
        );
    }
    let cache = f.tmp.path().join("cache");
    let cache_text = cache.to_str().unwrap();
    assert!(
        eagle_query_probe(&e, &["fetch", "E@v1", "--cache-dir", cache_text])
            .unwrap_err()
            .contains("MIGRATION_REQUIRED")
    );
    let request = Request::parse("library_id: fixture\noperations:\n  - {action: register, request_id: successor, successor_of: 'C@v1', set: {title: C next}}\n").unwrap();
    let target = Target {
        library_id: "fixture".into(),
        library_path: f.probe.borrow().path.clone(),
    };
    assert!(
        batch::preview(
            &request,
            &f.tmp.path().join("request.yaml"),
            &target,
            &mut e
        )
        .unwrap_err()
        .contains("MIGRATION_REQUIRED")
    );
    let report = batch::apply(
        &request,
        &f.tmp.path().join("request.yaml"),
        &target,
        &mut e,
    )
    .unwrap();
    let report = serde_json::to_value(report).unwrap();
    assert_eq!(report["status"], "stopped");
    assert_eq!(report["operations"][0]["status"], "not-applied");
    assert!(
        report["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("MIGRATION_REQUIRED")
    );
    assert_eq!(f.probe.borrow().replacements, 0);
    let inspection = e.initialize_current_index(false).unwrap();
    assert_eq!(inspection["revision"], prior);
    assert_eq!(inspection["itemId"], "FIXED");
    let ready = e.migrate_fixed_index(&prior, false).unwrap();
    assert_eq!(ready["status"], "ready");
    assert_eq!(
        ready["unresolvedParents"],
        json!([
            {"id":"p1","from":"C@v1","to":"A@v1","parent":null,"preservedIn":"relations"},
            {"id":"p2","from":"C@v2","to":"B@v1","parent":null,"preservedIn":"relations"},
            {"id":"p3","from":"D@v1","to":"A@v1","parent":null,"preservedIn":"relations"},
            {"id":"p4","from":"D@v1","to":"B@v1","parent":null,"preservedIn":"relations"},
            {"id":"same-external-1","from":"G@v1","to":"E@v1","parent":null,"preservedIn":"relations"},
            {"id":"same-external-2","from":"G@v1","to":"E@v2","parent":null,"preservedIn":"relations"}
        ])
    );
    assert_eq!(fs::read(&path).unwrap(), backup_bytes);
    assert_eq!(f.probe.borrow().replacements, 0);
    let done = e.migrate_fixed_index(&prior, true).unwrap();
    assert_eq!(done["revision"], ready["revision"]);
    assert_eq!(f.probe.borrow().replacements, 1);
    let mut e = f.reopen_fixed();
    let loaded = e.load().unwrap();
    assert_eq!(loaded.revision, ready["revision"].as_str().unwrap());
    assert_eq!(loaded.manifest["relations"], old_manifest()["relations"]);
    assert_eq!(loaded.manifest["currentByLineage"], json!({}));
    assert!(loaded.manifest["resources"][2]["versions"][0]["parent"].is_null());
    assert!(loaded.manifest["resources"][3]["versions"][0]["parent"].is_null());
    assert_eq!(
        loaded.manifest["resources"][2]["versions"][2]["parent"],
        "C@v2"
    );
    assert_eq!(loaded.manifest["resources"][2]["lineageId"], "C");
    assert_eq!(loaded.manifest["resources"][5]["lineageId"], "E");
    assert_eq!(
        loaded.manifest["resources"][5]["versions"][0]["parent"],
        "E@v1"
    );
    assert_eq!(loaded.manifest["resources"][8]["lineageId"], "E");
    assert!(loaded.manifest["resources"][8]["versions"][0]["parent"].is_null());
    assert_eq!(
        loaded.manifest["resources"][4]["versions"][0]["file"]["sha256"],
        "a".repeat(64)
    );
    let state = e.current().unwrap();
    assert_eq!(state.edges.len(), 12);
    for reference in ["S@v1", "M@v1", "F@v2"] {
        assert_eq!(state.version_index.versions[reference].current, None);
    }
    let remove =
        Request::parse("library_id: fixture\noperations: [{action: relation-remove, id: p3}]\n")
            .unwrap();
    assert!(
        batch::preview(&remove, &f.tmp.path().join("request.yaml"), &target, &mut e)
            .unwrap_err()
            .contains("immutable")
    );
    let plan = batch::preview(
        &request,
        &f.tmp.path().join("request.yaml"),
        &target,
        &mut e,
    )
    .unwrap();
    assert_eq!(plan["summary"]["ref"], "C@v4");

    let isolated = Fixture::new();
    let backup_path = isolated.fixed(&json!({
        "schemaVersion":1,"libraryId":"fixture","resources":[],"relations":[]
    }));
    fs::write(&backup_path, backup_bytes).unwrap();
    let reader = isolated.reopen_fixed();
    assert_eq!(
        reader.initialize_current_index(false).unwrap()["revision"],
        prior
    );
    let restored: Value = serde_json::from_slice(&fs::read(backup_path).unwrap()).unwrap();
    assert_eq!(restored["payload"]["manifest"]["schemaVersion"], 1);
    assert_eq!(
        restored["payload"]["manifest"]["relations"],
        old_manifest()["relations"]
    );
}

#[test]
fn ambiguous_same_id_parents_do_not_hide_unique_cross_id_ancestry() {
    // A locally ambiguous version must not hide a unique cross-ID ancestor.
    let mixed = Fixture::new();
    let mixed_path = mixed.fixed(&json!({
        "schemaVersion":1,"libraryId":"fixture",
        "resources":[
            {"id":"P","title":"P","versions":[{"id":"p1"}]},
            {"id":"R","title":"R","versions":[{"id":"v1"},{"id":"v2"},{"id":"v3"}]}
        ],
        "relations":[
            {"id":"cross","type":"version-parent","from":"R@v1","to":"P@p1"},
            {"id":"amb1","type":"version-parent","from":"R@v3","to":"R@v1"},
            {"id":"amb2","type":"version-parent","from":"R@v3","to":"R@v2"}
        ]
    }));
    mixed.probe.borrow_mut().replacement = Some(ReplaceFixture::SaveWithoutReceipt);
    let mixed_prior = sha(&fs::read(&mixed_path).unwrap());
    let mixed_writer = mixed.reopen_fixed();
    let mixed_ready = mixed_writer
        .migrate_fixed_index(&mixed_prior, false)
        .unwrap();
    assert_eq!(
        mixed_ready["unresolvedParents"],
        json!([
            {"id":"amb1","from":"R@v3","to":"R@v1","parent":null,"preservedIn":"relations"},
            {"id":"amb2","from":"R@v3","to":"R@v2","parent":null,"preservedIn":"relations"}
        ])
    );
    mixed_writer
        .migrate_fixed_index(&mixed_prior, true)
        .unwrap();
    let mixed_loaded = mixed.reopen_fixed().load().unwrap().manifest;
    let resource = mixed_loaded["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|resource| resource["id"] == "R")
        .unwrap();
    let versions = resource["versions"].as_array().unwrap();
    let version = |id: &str| versions.iter().find(|version| version["id"] == id).unwrap();
    assert_eq!(version("v1")["parent"], "P@p1");
    assert!(version("v3")["parent"].is_null());
    assert_eq!(
        mixed_loaded["relations"],
        json!([
            {"id":"cross","type":"version-parent","from":"R@v1","to":"P@p1"},
            {"id":"amb1","type":"version-parent","from":"R@v3","to":"R@v1"},
            {"id":"amb2","type":"version-parent","from":"R@v3","to":"R@v2"}
        ])
    );
}

#[test]
fn migration_reports_stale_and_distinguishes_rejected_from_unknown() {
    for (mode, expected) in [
        (ReplaceFixture::RejectMissingSource, "WRITE_NOT_APPLIED"),
        (ReplaceFixture::Unconfirmed, "WRITE_OUTCOME_UNKNOWN"),
    ] {
        let f = Fixture::new();
        let path = f.fixed(&old_manifest());
        f.probe.borrow_mut().replacement = Some(mode);
        let original = fs::read(&path).unwrap();
        let prior = sha(&original);
        let e = f.reopen_fixed();
        assert!(
            e.migrate_fixed_index(&"0".repeat(64), true)
                .unwrap_err()
                .contains("STALE_INDEX")
        );
        assert_eq!(f.probe.borrow().replacements, 0);
        assert!(
            e.migrate_fixed_index(&prior, true)
                .unwrap_err()
                .contains(expected)
        );
        assert_eq!(f.probe.borrow().replacements, 1);
        assert_eq!(fs::read(&path).unwrap(), original);
    }
}
