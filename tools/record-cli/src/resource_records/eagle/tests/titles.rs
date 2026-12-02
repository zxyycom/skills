//! Lifecycle regressions for formal titles and the maintenance boundary.

use super::*;

#[test]
fn current_requires_titles_for_both_kinds_without_guessing_or_mirroring() {
    for kind in ["resource", "collection"] {
        for title in [
            None,
            Some(json!("")),
            Some(json!(" \t\u{3000} ")),
            Some(json!("invalid\0title")),
            Some(json!(8)),
            Some(Value::Null),
        ] {
            let f = Fixture::new();
            let mut record = json!({"id":"untitled","kind":kind});
            if let Some(title) = title {
                record["title"] = title;
            }
            if kind == "resource" {
                record["versions"] = json!([{"id":"v1","file":{
                    "ref":"untitled@v1","filename":"plausible-title.png","objectId":"ORIGINAL",
                    "registrationKey":"sample","sha256":"a".repeat(64)
                }}]);
            }
            f.fixed(&json!({"schemaVersion":1,"libraryId":"fixture",
                "resources":[record],"relations":[]}));
            let eagle = f.reopen_fixed();
            let error = eagle_query_probe(&eagle, &["show", "untitled"]).unwrap_err();
            assert!(error.contains("MIGRATION_REQUIRED"), "{error}");
            assert!(!f.tmp.path().join("stable-cache").exists());
            let inspection = eagle.initialize_current_index(false).unwrap();
            assert_eq!(inspection["untitledRecordIds"], json!(["untitled"]));
            // Exercise title validation after the daily v2 schema gate, not only
            // the earlier v1 migration rejection.
            let v2 = Fixture::new();
            let mut daily_record = record.clone();
            if kind == "resource" {
                daily_record["lineageId"] = json!("untitled");
                daily_record["versions"][0]["parent"] = Value::Null;
                daily_record["versions"][0]["snapshot"] = json!({"title":"Historical", "tags":[], "collections":[], "uses":[], "body":""});
                daily_record["versions"][0]["file"]["originRef"] = json!("untitled@v1");
            }
            v2.fixed(&json!({"schemaVersion":2,"libraryId":"fixture", "idHighWater":0,
                "currentByLineage":{},"receipts":{},"cardPlans":{},"resources":[daily_record],"relations":[]}));
            let daily = v2.reopen_fixed();
            let error = eagle_query_probe(&daily, &["show", "untitled"]).unwrap_err();
            assert!(
                error.contains("missing or invalid non-empty title for untitled"),
                "{error}"
            );
            assert_eq!(
                daily.initialize_current_index(false).unwrap()["untitledRecordIds"],
                json!(["untitled"])
            );
            assert!(!v2.tmp.path().join("stable-cache").exists());
        }
    }
}

#[test]
#[cfg(feature = "eagle-maintenance-trial")]
fn maintenance_can_inspect_untitled_history_without_enabling_daily_reads() {
    let f = Fixture::new();
    let revision = f.add_legacy(None, &json!({"schemaVersion":1,"libraryId":"fixture",
        "resources":[{"id":"legacy-resource","versions":[]},{"id":"legacy-collection","kind":"collection","title":" "}],
        "relations":[]}));
    let eagle = f.reopen();
    let error = eagle_query_probe(&eagle, &["show"]).unwrap_err();
    assert!(
        error.contains("INDEX_REQUIRED") && error.contains("isolated maintenance-trial builds"),
        "{error}"
    );
    assert!(f.probe.borrow().gets.is_empty());
    let observed = eagle.initialize_current_index(false).unwrap();
    assert_eq!(observed["revision"], revision);
    assert_eq!(observed["status"], "read-only");
    assert_eq!(
        observed["untitledRecordIds"],
        json!(["legacy-resource", "legacy-collection"])
    );
    assert!(!f.tmp.path().join("stable-cache").exists());
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (0, 0));
}

#[test]
fn missing_first_title_stops_only_at_that_item_before_eagle_side_effects() {
    for unnamed in [
        "{action: register, ref: new@v1/member, source: unique-file-name.png}",
        "{action: pack-create, ref: new@v1, members: [{id: borrowed, target: R@v1}]}",
    ] {
        let f = Fixture::writable_fixed(json!([]));
        f.source();
        let path = f.tmp.path().join("request.yaml");
        let target = Target {
            library_id: "fixture".into(),
            library_path: f.probe.borrow().path.clone(),
        };
        let request = Request::parse(&format!("library_id: fixture\noperations:\n\
            \x20 - {{action: register, ref: R@v1, source: unique-file-name.png, title: Named resource}}\n\
            \x20 - {unnamed}\n\
            \x20 - {{action: metadata-update, id: R, expected: {{title: Named resource}}, set: {{title: Later rename}}}}\n"
        )).unwrap();
        let preview = serde_json::to_value(request.preview(&path).unwrap()).unwrap();
        assert_eq!(preview["status"], "static-passed");
        assert!(
            preview["operations"][1]["unchecked"]
                .to_string()
                .contains("title")
        );

        let report = batch::apply(&request, &path, &target, &mut f.reopen_fixed()).unwrap();
        let report = serde_json::to_value(report).unwrap();
        assert_eq!(report["operations"][0]["status"], "applied", "{report}");
        assert_eq!(report["operations"][1]["status"], "not-applied", "{report}");
        assert!(
            report["operations"][1]["reason"]
                .as_str()
                .unwrap()
                .contains("TITLE_REQUIRED")
        );
        assert_eq!(
            report["operations"][2]["status"], "not-executed",
            "{report}"
        );
        let current = f.reopen_fixed().current().unwrap();
        assert_eq!(current.records.len(), 1);
        assert_eq!(
            current.record("R").unwrap().title.as_deref(),
            Some("Named resource")
        );
        let p = f.probe.borrow();
        assert_eq!((p.adds, p.replacements), (1, 1));
    }
}
