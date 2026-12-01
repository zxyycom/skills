use super::ready_report;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const GROUPED: &str = "operations: [{action: publish, selectors: [first, second]}]";
const SPLIT: &str =
    "operations: [{action: publish, selectors: [first]}, {action: publish, selectors: [second]}]";

fn fixture() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let collection = root.path().join("docs/investigations");
    fs::create_dir_all(&collection).unwrap();
    fs::write(
        collection.join("_candidate.261106-first"),
        ready_report(
            "261106-first",
            "relations:\n  - type: \"补充\"\n    target: \"261106-second\"\n    summary: \"prior reason\"",
            "",
        ),
    )
    .unwrap();
    fs::write(
        collection.join("_candidate.261106-second"),
        ready_report("261106-second", "relations: []", ""),
    )
    .unwrap();
    root
}

fn run(root: &Path, args: &[&str], expected: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_investigation-report"))
        .current_dir(root)
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    let body: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stdout)));
    assert_eq!(output.status.code(), Some(expected), "{body}");
    assert_eq!(body["ok"], expected == 0);
    body
}

fn batch(root: &Path, yaml: &str, mode: &str, code: i32) -> Value {
    let request = tempfile::NamedTempFile::new().unwrap();
    fs::write(request.path(), yaml).unwrap();
    let body = run(
        root,
        &[
            "batch",
            "--request-file",
            request.path().to_str().unwrap(),
            mode,
        ],
        code,
    );
    assert_eq!(body["command"], "batch");
    body
}

fn published_checkpoint(root: &Path) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let collection = root.join("docs/investigations");
    for suffix in ["first", "second"] {
        assert!(
            !collection
                .join(format!("_candidate.261106-{suffix}"))
                .exists()
        );
    }
    (
        fs::read(collection.join("261106-first.md")).unwrap(),
        fs::read(collection.join("261106-second.md")).unwrap(),
        fs::read(collection.join("investigation-index.json")).unwrap(),
    )
}

#[test]
fn grouped_publish_requires_one_action_and_matches_short_publish() {
    let batch_root = fixture();
    let root = batch_root.path();
    let collection = root.join("docs/investigations");
    let candidate = |suffix| collection.join(format!("_candidate.261106-{suffix}"));
    let first = fs::read(candidate("first")).unwrap();
    let second = fs::read(candidate("second")).unwrap();
    let unchanged = || {
        assert_eq!(fs::read(candidate("first")).unwrap(), first);
        assert_eq!(fs::read(candidate("second")).unwrap(), second);
        assert!(!collection.join("261106-first.md").exists());
        assert!(!collection.join("261106-second.md").exists());
        assert!(!collection.join("investigation-index.json").exists());
    };

    let split = batch(root, SPLIT, "--apply", 1);
    assert_eq!(split["result"]["operations"][0]["status"], "failed");
    assert!(
        split["result"]["operations"][0]["error"].is_object(),
        "{split}"
    );
    assert_eq!(split["result"]["operations"][1]["status"], "not-executed");
    unchanged();

    let short_preview = run(root, &["publish", "first", "second", "--preflight"], 0);
    assert_eq!(short_preview["command"], "publish");
    let preview = batch(root, GROUPED, "--preflight", 0);
    let planned = &preview["result"]["operations"][0]["result"];
    assert_eq!(planned, &short_preview["result"]);
    assert_eq!(planned["preflight"], true);
    assert_eq!(planned["changed"], false);
    assert_eq!(
        planned["publishedIds"],
        json!(["261106-first", "261106-second"])
    );
    unchanged();

    let done = batch(root, GROUPED, "--apply", 0);
    let result = &done["result"]["operations"][0]["result"];
    assert_eq!(result["committed"], true);
    assert_eq!(
        result["publishedIds"],
        json!(["261106-first", "261106-second"])
    );
    let actual = published_checkpoint(root);
    let index: Value = serde_json::from_slice(&actual.2).unwrap();
    assert_eq!(
        index["entries"]["261106-first"]["relations"][0]["target"],
        "261106-second"
    );

    let short_root = fixture();
    let short = run(short_root.path(), &["publish", "first", "second"], 0);
    assert_eq!(short["command"], "publish");
    assert_eq!(result, &short["result"]);
    assert_eq!(actual, published_checkpoint(short_root.path()));
}

#[test]
fn explicit_relation_clear_updates_index_and_markdown_only_for_selected_report() {
    let fixture = fixture();
    let root = fixture.path();
    batch(root, GROUPED, "--apply", 0);
    let before = published_checkpoint(root);
    let response = batch(
        root,
        "operations: [{action: set-relations, sources: [{selector: first, relations: []}]}]",
        "--apply",
        0,
    );
    let result = &response["result"]["operations"][0]["result"];
    assert_eq!(result["committed"], true);
    let review = &result["relationReview"]["sources"];
    assert_eq!(review.as_array().unwrap().len(), 1);
    assert_eq!(review[0]["sourceId"], "261106-first");
    assert_eq!(review[0]["before"][0]["summary"], "prior reason");
    assert_eq!(review[0]["after"], json!([]));
    let after = published_checkpoint(root);
    assert_ne!(before.0, after.0);
    assert_eq!(before.1, after.1);
    let frontmatter = std::str::from_utf8(&after.0)
        .unwrap()
        .split("---")
        .nth(1)
        .unwrap();
    let parsed = yaml_rust2::YamlLoader::load_from_str(frontmatter).unwrap();
    assert!(parsed[0]["relations"].as_vec().unwrap().is_empty());
    let index: Value = serde_json::from_slice(&after.2).unwrap();
    assert_eq!(index["entries"]["261106-first"]["relations"], json!([]));
    assert_eq!(index["entries"]["261106-second"]["relations"], json!([]));
}
