use serde_json::{Value, json};
use std::{fs, process::Command};

#[test]
fn offline_show_and_apply_use_the_explicit_main_index() {
    let root = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let library = root.path().join("missing.library");
    let index = root.path().join("main.json");
    let request = root.path().join("request.yaml");
    let historical_body = "historical body";
    let before = json!({"schemaVersion":2,"libraryId":"demo","idHighWater":0,
        "resources":[{"id":"A","title":"Original","lineageId":"A","versions":[{
            "id":"v1","parent":null,"snapshot":{"title":"Original","tags":[],"collections":[],"uses":[],"body":historical_body}
        },{"id":"v2","parent":"A@v1","snapshot":{"title":"Original","tags":[],"collections":[],"uses":[],"body":"Head"}}]}],
        "relations":[],"receipts":{},"currentByLineage":{"A":"A@v2"}})
    .to_string();
    fs::write(&index, &before).unwrap();
    fs::write(
        root.path().join("body.md"),
        "# 气💡\n[relative](missing.png)\n",
    )
    .unwrap();
    fs::write(&request, format!("library_id: demo\noperations:\n- {{action: metadata-update, ref: 'A@v1', expected: {{body: {}}}, set: {{body_file: body.md}}}}\n", json!(historical_body))).unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_resource-records"))
            .env("LOCALAPPDATA", root.path())
            .env("HOME", root.path())
            .env("RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID", "not-a-valid-id!")
            .env("RESOURCE_RECORDS_EAGLE_TRIAL_LIBRARY", &library)
            .args(["--json", "--adapter", "eagle", "--library"])
            .arg(&library)
            .args(["--library-id", "demo", "--index-path"])
            .arg(&index)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{args:?}: {out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let show = run(&["show", "A@v1"]);
    assert_eq!(
        show["result"]["selected"]["snapshot"]["body"],
        historical_body
    );
    let request = request.to_str().unwrap();
    assert_eq!(
        run(&["batch", "--request-file", request, "--apply"])["result"]["status"],
        "applied"
    );
    let manifest: Value = serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
    assert_eq!(
        manifest["resources"][0]["versions"][0]["snapshot"]["body"],
        "# 气💡\n[relative](missing.png)\n"
    );
    assert!(!library.exists());
}
