use super::*;

#[test]
fn grouped_show_preserves_same_id_bodies_and_continues_after_failure() {
    let temp = setup();
    let cwd = temp.path();
    source(&cwd.join("second"), "notes/reports", "a");
    fs::write(
        cwd.join("second/notes/reports/a.md"),
        "---\ntitle: \"Shared marker\"\nid: \"260101-a\"\n---\nsecond body\n",
    )
    .unwrap();
    let shown = successful(&invoke(cwd, &["show", "260101-a", "--json"]));
    let sources = shown["result"]["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 2);
    for (i, marker) in ["needle in body", "second body"].iter().enumerate() {
        assert_eq!(sources[i]["ok"], true);
        assert_eq!(sources[i]["result"]["id"], "260101-a");
        assert!(
            sources[i]["result"]["markdown"]
                .as_str()
                .unwrap()
                .contains(marker)
        );
    }
    fs::remove_file(cwd.join("first/research/reports/investigation-index.json")).unwrap();
    let output = invoke(cwd, &["show", "260101-a", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let value = parse(&output);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], "source-query-failed");
    let sources = value["result"]["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0]["error"]["code"], "index-not-found");
    assert_eq!(sources[0]["ok"], false);
    assert_eq!(sources[1]["ok"], true);
    assert!(
        sources[1]["result"]["markdown"]
            .as_str()
            .unwrap()
            .contains("second body")
    );
}
