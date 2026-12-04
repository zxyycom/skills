use super::*;

#[test]
fn deep_specs_never_publish_an_unreadable_index() {
    let d = fixture();
    let p = d.path();
    let index = p.join("resources/resource-index.json");
    let base = p.join("resources/records/base.md");
    let text = fs::read_to_string(&base).unwrap();
    let nested = format!("{}0{}", "[".repeat(132), "]".repeat(132));
    fs::write(
        base,
        text.replacen(
            "role: primary",
            &format!("role: primary\n        specs: {{nested: {nested}}}"),
            1,
        ),
    )
    .unwrap();
    let (out, result) = run(p, &["maintenance", "rebuild-index", "--apply"]);
    if out.status.success() {
        let (checked, diagnostic) = run(p, &["maintenance", "check-index"]);
        assert!(
            checked.status.success(),
            "published index must be readable: {diagnostic}"
        );
    } else {
        assert_eq!(out.status.code(), Some(1), "{result}");
        assert!(!index.exists(), "rejection must precede creation");
    }
}

#[test]
fn downstream_selection_of_pack_member_keeps_original_anchor() {
    let d = fixture();
    let p = d.path();
    assert!(
        run(p, &["maintenance", "rebuild-index", "--apply"])
            .0
            .status
            .success()
    );
    let (out, v) = run(
        p,
        &[
            "trace",
            "pack@v1/frame",
            "--type",
            "selection",
            "--direction",
            "downstream",
        ],
    );
    assert!(out.status.success(), "{v}");
    assert_eq!(v["result"]["anchor"], "pack@v1/frame");
    assert!(
        v["result"]["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "selection" && e["from"] == "root" && e["to"] == "pack@v1/frame"),
        "{v}"
    );
}
