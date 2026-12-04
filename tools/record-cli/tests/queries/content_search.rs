use super::*;

fn investigation_state(name: &str, id: &str) -> Value {
    json!({"formedAt":"2026-01-01T00:00:00Z","name":name,"question":"A question","relations":[],"resourceIds":[],"sourcePath":format!("{id}.md"),"tags":["topic"],"title":"A title"})
}

fn search_investigation_needle(root: &std::path::Path, bytes: &[u8]) -> Value {
    use record_cli::queries::{
        matcher::MatchMode,
        options::{SearchOptions, SearchScope},
    };
    let snapshot = QuerySnapshot::new(parse_index(bytes, &investigation::Definition).unwrap());
    let root = record_cli::source::open_root(root).unwrap();
    let opts = SearchOptions {
        text: "needle".into(),
        scope: SearchScope::Content,
        mode: MatchMode::All,
        tags: vec![],
        relation: RelationFilter {
            related_to: None,
            direction: None,
            relation_type: None,
        },
        limit: 1,
    };
    let result = iq::project_content(
        &root,
        "docs/investigations",
        &snapshot,
        &opts,
        iq::FormationRange {
            from: None,
            to: None,
        },
    )
    .unwrap();
    serde_json::to_value(result).unwrap()
}

#[test]
fn investigation_content_search_distinguishes_exact_and_lower_bound_counts() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("docs/investigations");
    fs::create_dir_all(&dir).unwrap();
    let mut entries = json!({
        "260101-a": investigation_state("a", "260101-a"),
        "260101-b": investigation_state("b", "260101-b"),
    });
    for id in ["260101-a", "260101-b"] {
        fs::write(
            dir.join(format!("{id}.md")),
            format!("---\ntitle: \"A title\"\nid: \"{id}\"\n---\nneedle text\n"),
        )
        .unwrap();
    }
    let value =
        search_investigation_needle(root.path(), &fixture("investigations", entries.clone()));
    assert_eq!(
        value["searchInfo"]["counts"],
        json!({"matched":{"value":2,"precision":"exact"},"returned":1})
    );
    assert_eq!(
        value["searchInfo"]["coverage"],
        json!({"scanComplete":true,"resultsComplete":false,"previewsComplete":true,"reasons":["max-records"]})
    );
    assert_eq!(
        value["entries"][0]["previews"][1],
        json!({"line":5,"column":1,"preview":"needle text","ranges":[{"start":0,"end":6}]})
    );

    // The third file is deliberately absent: reading it after the hidden hit would fail.
    entries["260101-c"] = investigation_state("c", "260101-c");
    let value = search_investigation_needle(root.path(), &fixture("investigations", entries));
    assert_eq!(
        value["searchInfo"]["counts"],
        json!({"matched":{"value":2,"precision":"lower-bound"},"returned":1})
    );
    assert_eq!(value["searchInfo"]["coverage"]["scanComplete"], false);
}

#[test]
fn cli_rejects_unpaired_surrogate_with_actionable_structured_error() {
    use std::{fs, process::Command};
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("docs/investigations");
    fs::create_dir_all(&dir).unwrap();
    let bytes = fixture(
        "investigations",
        json!({"260101-one":{"formedAt":"2026-01-01T00:00:00Z","name":"one","question":"A question","relations":[],"resourceIds":[],"sourcePath":"260101-one.md","tags":["topic"],"title":"MARKER"}}),
    );
    let json = String::from_utf8(bytes)
        .unwrap()
        .replace("\"MARKER\"", r#""\ud800""#);
    fs::write(dir.join("investigation-index.json"), json).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_investigation-report"))
        .args(["show", "--json", "--root", root.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["error"]["code"], "unsupported-unpaired-surrogate");
    assert!(result["error"]["recovery"].is_string());
    assert!(
        result["error"]["path"]
            .as_str()
            .unwrap()
            .ends_with("investigation-index.json")
    );
}

#[test]
fn investigation_content_search_accepts_initial_bom_without_changing_search_text() {
    use record_cli::queries::{
        matcher::MatchMode,
        options::{SearchOptions, SearchScope},
    };
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("docs/investigations");
    fs::create_dir_all(&dir).unwrap();
    let bytes = fixture(
        "investigations",
        json!({"260101-one": investigation_state("one", "260101-one")}),
    );
    let path = dir.join("260101-one.md");
    let snapshot = QuerySnapshot::new(parse_index(&bytes, &investigation::Definition).unwrap());
    let handle = record_cli::source::open_root(root.path()).unwrap();
    let options = SearchOptions {
        text: "needle".into(),
        scope: SearchScope::Content,
        mode: MatchMode::Phrase,
        tags: vec![],
        relation: RelationFilter {
            related_to: None,
            direction: None,
            relation_type: None,
        },
        limit: 1,
    };
    let search = || {
        iq::project_content(
            &handle,
            "docs/investigations",
            &snapshot,
            &options,
            iq::FormationRange {
                from: None,
                to: None,
            },
        )
        .unwrap()
    };
    fs::write(
        &path,
        "\u{feff}---\ntitle: \"A title\"\nid: \"260101-one\"\n---\nneedle\n",
    )
    .unwrap();
    let result = serde_json::to_value(search()).unwrap();
    assert_eq!(
        result["entries"][0]["previews"][1],
        json!({"line":5,"column":1,"preview":"needle","ranges":[{"start":0,"end":6}]})
    );
    let delimiter_options = SearchOptions {
        text: "---".into(),
        ..options.clone()
    };
    let delimiter_result = serde_json::to_value(
        iq::project_content(
            &handle,
            "docs/investigations",
            &snapshot,
            &delimiter_options,
            iq::FormationRange {
                from: None,
                to: None,
            },
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        delimiter_result["entries"][0]["previews"][0],
        json!({"line":1,"column":2,"preview":"\u{feff}---","ranges":[{"start":1,"end":4}]})
    );
    fs::write(
        &path,
        "---\ntitle: \"A title\"\nid: \"260101-one\"\n---\nneedle\n",
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(search()).unwrap()["entries"][0]["previews"][1],
        result["entries"][0]["previews"][1]
    );
}
