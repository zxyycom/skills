use super::*;

#[test]
fn conflicting_frozen_member_edges_are_rejected_on_read_even_with_a_matching_edge() {
    for (other, terminal, reported) in [
        ("R@v2", false, "R@v2"),
        ("P@v4#main", false, "P@v4/main"),
        ("external evidence", true, "<terminal>"),
    ] {
        let mut index = super::migrated_pack::manifest();
        index["relations"] = json!([
            {"id":"matched","from":"P@v4#borrowed","to":"R@v2/main","type":"member"},
            {"id":"contradiction","from":"P@v4/borrowed","to":other,
                "type":"member","terminal":terminal}
        ]);
        let f = Fixture::new();
        f.fixed(&write::migration_baseline(&index).unwrap());
        let error = trace_member(&f).unwrap_err();
        assert!(
            error.contains("P@v4/borrowed requires target R@v2/main"),
            "{error}"
        );
        assert!(error.ends_with(&format!("points to {reported}")), "{error}");
        assert!(!f.tmp.path().join("stable-cache").exists());
    }
}

#[test]
fn relation_edits_cannot_diverge_from_the_exact_frozen_member_target() {
    let f = Fixture::writable_fixed(super::migrated_pack::manifest()["resources"].clone());
    let mut writer = f.reopen_fixed();
    let good = add("kept", "P@v4#borrowed", "R@v2#main", "member");
    let manual_reference = add("reference", "P@v4/borrowed", "P@v4/main", "reference");
    let manual_member = add("owned-link", "P@v4/owned", "P@v4/main", "member");
    for op in [good, manual_reference, manual_member] {
        let plan = writer.prepare(&op, None).unwrap();
        writer.commit(&op, &plan).unwrap();
        assert_eq!(writer.read_back(&op, &plan).status, ItemStatus::Applied);
    }

    let trace = trace_member(&f).unwrap();
    assert_eq!(trace["edges"].as_array().unwrap().len(), 1);
    assert_eq!(trace["edges"][0]["id"], "kept");
    assert_eq!(trace["edges"][0]["to"], "R@v2/main");
    let prior = f.reopen_fixed().current().unwrap().revision;
    for rejected in [
        add("bare", "P@v4/borrowed", "R@v2", "member"),
        add("other", "P@v4/borrowed", "P@v4/main", "member"),
        serde_json::from_value(json!({"action":"relation-update","id":"kept","to":"R@v2"}))
            .unwrap(),
    ] {
        let error = writer.prepare(&rejected, None).err().unwrap().to_string();
        assert!(
            error.contains("P@v4/borrowed requires target R@v2/main"),
            "{error}"
        );
    }
    let next = f.reopen_fixed().current().unwrap();
    assert_eq!(next.revision, prior);
    assert!(
        next.edges
            .iter()
            .any(|e| e.id.as_deref() == Some("owned-link"))
    );
    assert!(
        next.edges
            .iter()
            .any(|e| e.id.as_deref() == Some("reference"))
    );
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (0, 3));
}

fn add(id: &str, from: &str, to: &str, kind: &str) -> Operation {
    serde_json::from_value(json!({"action":"relation-add","id":id,"from":from,"to":to,"type":kind}))
        .unwrap()
}

fn trace_member(f: &Fixture) -> Result<Value, String> {
    eagle_query_probe(
        &f.reopen_fixed(),
        &["trace", "P@v4/borrowed", "--type", "member"],
    )
}
