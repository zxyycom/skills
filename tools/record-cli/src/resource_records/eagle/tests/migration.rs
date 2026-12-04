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
fn fixed_v1_is_read_only_and_preview_reports_unresolved_parents() {
    let f = Fixture::new();
    let path = f.fixed(&old_manifest());
    let backup_bytes = fs::read(&path).unwrap();
    let prior = sha(&backup_bytes);
    let e = f.reopen_fixed();
    assert!(e.current().err().unwrap().contains("MIGRATION_REQUIRED"));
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
}

#[test]
fn ambiguous_same_id_parents_do_not_hide_unique_cross_id_ancestry() {
    // A locally ambiguous version must not hide a unique cross-ID ancestor.
    let input = json!({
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
    });
    let mixed_loaded = write::migration_baseline(&input).unwrap();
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
fn migration_preview_rejects_a_stale_revision() {
    let f = Fixture::new();
    let path = f.fixed(&old_manifest());
    let original = fs::read(&path).unwrap();
    assert!(
        f.reopen_fixed()
            .migrate_fixed_index(&"0".repeat(64), false)
            .unwrap_err()
            .contains("STALE_INDEX")
    );
    assert_eq!(fs::read(&path).unwrap(), original);
}
