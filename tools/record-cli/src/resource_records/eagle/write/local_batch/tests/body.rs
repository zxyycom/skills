use super::*;

fn correction(reference: &str, expected: &str, set: &str) -> String {
    format!(
        "library_id: demo\noperations:\n- action: metadata-update\n  ref: '{reference}'\n  expected: {expected}\n  set: {set}\n"
    )
}

fn parse(fixture: &Fixture, yaml: &str) -> Result<Request, String> {
    Request::parse_eagle(yaml, &fixture.request, Some(fixture.index.library_path()))
}

fn apply_offline(fixture: &Fixture, request: &Request) -> Value {
    let report = apply_local(&fixture.index, request, &fixture.request, None, || {
        panic!("metadata-only edit tried to connect to Eagle")
    })
    .unwrap();
    json!(report)
}

fn resources(first: &str) -> Value {
    let version = |id: &str, parent: Value, body: &str| json!({"id":id,"parent":parent,"snapshot":{"title":"Original","tags":[],"collections":[],"uses":[],"body":body}});
    json!([
        {"id":"A","lineageId":"A","title":"Original","versions":[version("v1", Value::Null, first),version("v2", json!("A@v1"), "head")]},
        {"id":"B","lineageId":"B","title":"Original","versions":[version("v1", Value::Null, "")]}
    ])
}

fn seed(fixture: &Fixture, first: &str) {
    let mut manifest = fixture.index.require().unwrap().manifest;
    manifest["resources"] = resources(first);
    manifest["currentByLineage"] = json!({"A":"A@v2", "B":"B@v1"});
    fixture.index.edit().unwrap().write(&manifest).unwrap();
}

#[test]
fn body_file_and_inline_preview_and_replay_match_by_text() {
    let fixture = Fixture::new(0);
    seed(&fixture, "");
    let dir = fixture.request.with_file_name("notes");
    fs::create_dir(&dir).unwrap();
    let text = "[relative](missing.png)\r\n气💡\n";
    fs::write(dir.join("body.md"), text).unwrap();
    let file = correction("A@v1", "{body: ''}", "{body_file: body.md}")
        .replace("operations:", "path_root: notes\noperations:");
    let inline = correction("A@v1", "{body: ''}", &format!("{{body: {}}}", json!(text)));
    let (file, inline) = (
        parse(&fixture, &file).unwrap(),
        parse(&fixture, &inline).unwrap(),
    );
    let preview = |request| preview_local(&fixture.index, request, &fixture.request).unwrap();
    let digest = preview(&file)["planDigest"].as_str().unwrap().to_owned();
    assert_eq!(preview(&inline)["planDigest"], digest);
    assert_eq!(apply_offline(&fixture, &file)["status"], "applied");
    let saved = fixture.index.require().unwrap();
    assert_eq!(
        saved.manifest["resources"][0]["versions"][0]["snapshot"]["body"],
        text
    );
    let replay = apply_offline(&fixture, &inline);
    assert_eq!(replay["operations"][0]["evidence"]["replayed"], true);
    assert_eq!(fixture.index.require().unwrap().bytes, saved.bytes);

    let wrong = correction("A@v1", "{body: wrong}", "{body: ''}");
    let rejected = apply_offline(&fixture, &parse(&fixture, &wrong).unwrap());
    assert_eq!(rejected["status"], "stopped");
    assert_eq!(fixture.index.require().unwrap().bytes, saved.bytes);
    let clear = correction("A@v1", &format!("{{body: {}}}", json!(text)), "{body: ''}");
    assert_eq!(
        apply_offline(&fixture, &parse(&fixture, &clear).unwrap())["status"],
        "applied"
    );
    assert_eq!(
        fixture.index.require().unwrap().manifest["resources"][0]["versions"][0]["snapshot"]["body"],
        ""
    );
}

#[test]
fn body_file_parsing_rejects_conflicting_inputs_and_unsafe_files() {
    let root = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let dir = root.path();
    fs::create_dir(dir.join("folder.md")).unwrap();
    fs::write(dir.join("original.md"), "original").unwrap();
    fs::hard_link(dir.join("original.md"), dir.join("linked.md")).unwrap();
    fs::write(dir.join("invalid.md"), [0xff]).unwrap();
    for (set, reason) in [
        ("{body: '', body_file: original.md}", "mutually exclusive"),
        ("{body_file: ../escaped.md}", "beneath path_root"),
        ("{body_file: folder.md}", "regular"),
        ("{body_file: linked.md}", "unlinked"),
        ("{body_file: invalid.md}", "UTF-8"),
    ] {
        let error = Request::parse_eagle(
            &correction("A@v1", "{body: ''}", set),
            &dir.join("request.yaml"),
            None,
        )
        .unwrap_err();
        assert!(error.contains(reason), "{set}: {error}");
    }
}

#[test]
fn body_limit_counts_markdown_and_unicode_code_points_across_versions() {
    // The documented 1000-code-point limit includes the heading and line break.
    let at_limit = format!("#\n{}", "💡".repeat(998));
    let excess = format!("{at_limit}界");
    let manifest = json!({"resources": resources(&excess)});
    assert_eq!(
        json!(LocalIndex::body_violations(&manifest)),
        json!([{"ref":"A@v1","length":1001,"limit":1000}])
    );
    let manifest = json!({"resources": resources(&at_limit)});
    assert!(LocalIndex::body_violations(&manifest).is_empty());
}

#[test]
fn affected_legacy_body_blocks_edits_but_can_be_repaired_without_touching_the_head() {
    let fixture = Fixture::new(0);
    let excess = "💡".repeat(1001);
    seed(&fixture, &excess);
    let correct = |reference: &str, expected: &str, set: &str| {
        let request = parse(&fixture, &correction(reference, expected, set)).unwrap();
        apply_offline(&fixture, &request)
    };
    let before = fixture.index.require().unwrap().bytes;
    let rejected = correct("A@v1", "{title: Original}", "{title: New}");
    assert_eq!(rejected["status"], "stopped", "{rejected}");
    assert!(rejected["reason"].as_str().unwrap().contains("A@v1"));
    assert_eq!(fixture.index.require().unwrap().bytes, before);

    assert_eq!(
        correct("B@v1", "{title: Original}", "{title: Unrelated}")["status"],
        "applied"
    );
    let saved = fixture.index.require().unwrap();
    assert_eq!(
        saved.manifest["resources"][0]["versions"][0]["snapshot"]["body"],
        excess
    );
    let repaired = format!("#\n{}", "💡".repeat(998));
    assert_eq!(
        correct(
            "A@v1",
            &format!("{{body: {}}}", json!(excess)),
            &format!("{{body: {}}}", json!(repaired))
        )["status"],
        "applied"
    );
    let saved = fixture.index.require().unwrap();
    assert_eq!(
        saved.manifest["resources"][0]["versions"][0]["snapshot"]["body"],
        repaired
    );
    assert_eq!(
        saved.manifest["resources"][0]["versions"][1]["snapshot"]["body"],
        "head"
    );

    let rejected = correct(
        "A@v1",
        &format!("{{body: {}}}", json!(repaired)),
        &format!("{{body: {}}}", json!(excess)),
    );
    assert_eq!(rejected["status"], "stopped", "{rejected}");
    assert_eq!(fixture.index.require().unwrap().bytes, saved.bytes);
}
