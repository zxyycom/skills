//! Lifecycle regressions for formal titles and the maintenance boundary.

use super::*;

#[test]
fn current_requires_titles_for_both_kinds_without_guessing_or_mirroring() {
    for record in [
        json!({"id":"untitled","lineageId":"untitled","versions":[{
            "id":"v1","parent":null,
            "snapshot":{"title":"Historical","tags":[],"collections":[],"uses":[],"body":""},
            "file":{"ref":"untitled@v1","originRef":"untitled@v1","filename":"plausible-title.png",
                    "objectId":"ORIGINAL","registrationKey":"sample","sha256":"a".repeat(64)}
        }]}),
        json!({"id":"untitled","kind":"collection","title":" \u{3000} "}),
    ] {
        let f = Fixture::new();
        f.fixed(
            &json!({"schemaVersion":2,"libraryId":"fixture","idHighWater":0,
            "currentByLineage":{},"receipts":{},"resources":[record],"relations":[]}),
        );
        let eagle = f.reopen_fixed();
        let error = eagle_query_probe(&eagle, &["show", "untitled"]).unwrap_err();
        assert!(
            error.contains("missing or invalid non-empty title for untitled"),
            "{error}"
        );
        assert_eq!(
            eagle.initialize_current_index(false).unwrap()["untitledRecordIds"],
            json!(["untitled"])
        );
        assert!(!f.tmp.path().join("stable-cache").exists());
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
