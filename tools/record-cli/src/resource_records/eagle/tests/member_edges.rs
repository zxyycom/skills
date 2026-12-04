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

fn trace_member(f: &Fixture) -> Result<Value, String> {
    eagle_query_probe(
        &f.reopen_fixed(),
        &["trace", "P@v4/borrowed", "--type", "member"],
    )
}
