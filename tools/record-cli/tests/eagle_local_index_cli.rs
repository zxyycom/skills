use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, process::Command};

struct Fixture {
    root: tempfile::TempDir,
    library: PathBuf,
    index: PathBuf,
    request: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
        let library = root.path().join("missing.library");
        let index = root.path().join("index.json");
        let request = root.path().join("request.yaml");
        let fixture = Self {
            root,
            library,
            index,
            request,
        };
        fixture.seed("", "");
        fixture
    }

    fn seed(&self, first: &str, second: &str) {
        let resource = |id: &str, body: &str| {
            json!({"id":id,"title":id,"lineageId":id,"versions":[{
            "id":"v1","parent":null,"snapshot":{"title":id,"tags":[],"collections":[],"uses":[],"body":body}
        }],"body":body})
        };
        let mut history = resource("B", second);
        history["body"] = json!("");
        history["versions"].as_array_mut().unwrap().push(json!({
            "id":"v2","parent":"B@v1","snapshot":{"title":"B","tags":[],"collections":[],"uses":[],"body":""}}));
        let manifest = json!({"schemaVersion":2,"libraryId":"demo","idHighWater":0,"resources":[resource("A",first),history,resource("C","")],
            "relations":[],"receipts":{},"currentByLineage":{"A":"A@v1","B":"B@v2","C":"C@v1"}});
        fs::write(&self.index, serde_json::to_vec(&manifest).unwrap()).unwrap();
    }

    fn run(&self, id: &str, args: &[&str], code: i32) -> Value {
        let out = Command::new(env!("CARGO_BIN_EXE_resource-records"))
            .env("LOCALAPPDATA", self.root.path())
            .env("HOME", self.root.path())
            .env("RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID", "not-a-valid-id!")
            .env("EAGLE_REPLACE_TOKEN", "fixture-not-a-token")
            .args(["--json", "--adapter", "eagle", "--library"])
            .arg(&self.library)
            .args(["--library-id", id, "--index-path"])
            .arg(&self.index)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?}: {out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        assert!(!self.library.exists());
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn batch(&self, yaml: &str, mode: Option<&str>, code: i32) -> Value {
        fs::write(&self.request, yaml).unwrap();
        let mut args = vec!["batch", "--request-file", self.request.to_str().unwrap()];
        args.extend(mode);
        self.run("demo", &args, code)
    }
}

fn correction(reference: &str, expected: &str, set: &str) -> String {
    format!(
        "library_id: demo\noperations:\n- action: metadata-update\n  ref: '{reference}'\n  expected: {expected}\n  set: {set}\n"
    )
}

#[test]
fn offline_body_file_and_inline_have_the_same_expected_and_replay_semantics() {
    let fixture = Fixture::new();
    let md = fixture.root.path().join("notes");
    fs::create_dir(&md).unwrap();
    let text = "[relative](missing.png)\n气💡\n";
    fs::write(md.join("body.md"), text).unwrap();
    let before = fs::read(&fixture.index).unwrap();
    let show = fixture.run("demo", &["show", "A@v1"], 0);
    assert_eq!(
        show["result"]["revision"],
        format!("{:x}", Sha256::digest(&before))
    );
    assert_eq!(
        fixture.run("wrong", &["show"], 1)["error"]["code"],
        "wrong-library"
    );
    assert!(
        fixture.run("demo", &["trace", "A@v1"], 0)["ok"]
            .as_bool()
            .unwrap()
    );
    let file = correction("A@v1", "{body: ''}", "{body_file: body.md}")
        .replace("operations:", "path_root: notes\noperations:");
    let inline = correction("A@v1", "{body: ''}", &format!("{{body: {}}}", json!(text)));
    assert_eq!(
        fixture.batch(&file, Some("--preview"), 0)["result"]["planDigest"],
        fixture.batch(&inline, Some("--preview"), 0)["result"]["planDigest"]
    );
    assert_eq!(
        fixture.batch(&file, Some("--apply"), 0)["result"]["operations"][0]["evidence"]["result"]["snapshot"]
            ["body"],
        text
    );
    let saved = fs::read(&fixture.index).unwrap();
    assert_eq!(
        fixture.batch(&inline, Some("--apply"), 0)["result"]["operations"][0]["evidence"]["replayed"],
        true
    );
    assert_eq!(fs::read(&fixture.index).unwrap(), saved);
    let wrong = correction("A@v1", "{body: wrong}", "{body: ''}");
    assert!(
        fixture.batch(&wrong, Some("--apply"), 1)["result"]["reason"]
            .as_str()
            .unwrap()
            .contains("A@v1.body")
    );
    let clear = correction("A@v1", &format!("{{body: {}}}", json!(text)), "{body: ''}");
    assert_eq!(
        fixture.batch(&clear, Some("--apply"), 0)["result"]["operations"][0]["evidence"]["result"]
            ["snapshot"]["body"],
        ""
    );
}

#[test]
fn body_file_rejects_double_input_escape_directories_and_links() {
    let fixture = Fixture::new();
    let dir = fixture.root.path();
    fs::create_dir(dir.join("folder.md")).unwrap();
    fs::write(dir.join("original.md"), "original").unwrap();
    fs::hard_link(dir.join("original.md"), dir.join("linked.md")).unwrap();
    fs::write(dir.join("invalid.md"), [0xff]).unwrap();
    let before = fs::read(&fixture.index).unwrap();
    for (set, reason) in [
        ("{body: '', body_file: original.md}", "mutually exclusive"),
        ("{body_file: ../escaped.md}", "beneath path_root"),
        ("{body_file: folder.md}", "regular"),
        ("{body_file: linked.md}", "unlinked"),
        ("{body_file: invalid.md}", "UTF-8"),
    ] {
        let response = fixture.batch(&correction("A@v1", "{body: ''}", set), Some("--apply"), 1);
        assert!(
            response["error"]["message"]
                .as_str()
                .unwrap()
                .contains(reason),
            "{response}"
        );
    }
    assert_eq!(fs::read(&fixture.index).unwrap(), before);
}

#[test]
fn unicode_body_limit_blocks_affected_versions_but_allows_unrelated_and_targeted_repair() {
    let fixture = Fixture::new();
    let at_limit = format!("#\n{}", "💡".repeat(998));
    let excess = format!("{at_limit}界");
    fixture.seed(&excess, &excess);
    let before = fs::read(&fixture.index).unwrap();
    let read = fixture.batch(&correction("A@v1", "{title: A}", "{title: New}"), None, 0);
    assert_eq!(
        read["result"]["bodyViolations"],
        json!([{"ref":"A@v1","length":1001,"limit":1000},{"ref":"B@v1","length":1001,"limit":1000}])
    );
    let rejected = fixture.batch(
        &correction("A@v1", "{title: A}", "{title: New}"),
        Some("--apply"),
        1,
    );
    for expected in ["A@v1", "1001", "1000"] {
        assert!(
            rejected["result"]["reason"]
                .as_str()
                .unwrap()
                .contains(expected),
            "{rejected}"
        );
    }
    assert_eq!(fs::read(&fixture.index).unwrap(), before);
    fixture.batch(
        &correction("C@v1", "{title: C}", "{title: Unrelated}"),
        Some("--apply"),
        0,
    );
    let old = format!("{{body: {}}}", json!(excess));
    let inline = format!("{{body: {}}}", json!(at_limit));
    fixture.batch(&correction("A@v1", &old, &inline), Some("--apply"), 0);
    let saved = || serde_json::from_slice::<Value>(&fs::read(&fixture.index).unwrap()).unwrap();
    let records = &saved()["resources"];
    assert_eq!(records[0]["versions"][0]["snapshot"]["body"], at_limit);
    assert_eq!(records[1]["versions"][0]["snapshot"]["body"], excess);
    fs::write(fixture.root.path().join("new.md"), &at_limit).unwrap();
    fixture.batch(
        &correction("B@v1", &old, "{body_file: new.md}"),
        Some("--apply"),
        0,
    );
    let records = &saved()["resources"];
    assert_eq!(records[1]["versions"][0]["snapshot"]["body"], at_limit);
    assert_eq!(records[1]["versions"][1]["snapshot"]["body"], "");
    let repaired_bytes = fs::read(&fixture.index).unwrap();
    fs::write(fixture.root.path().join("new.md"), &excess).unwrap();
    for set in [
        format!("{{body: {}}}", json!(excess)),
        "{body_file: new.md}".into(),
    ] {
        let result = fixture.batch(&correction("C@v1", "{body: ''}", &set), Some("--apply"), 1);
        assert!(
            result["result"]["reason"]
                .as_str()
                .is_some_and(|reason| reason
                    .contains("C@v1: body has 1001 Unicode code points (limit 1000)")),
            "{result}"
        );
        assert_eq!(fs::read(&fixture.index).unwrap(), repaired_bytes, "{set}");
    }
}
