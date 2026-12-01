//! Read a fixed v2 index using private, independent originals and a fresh adapter per query.
use super::*;
mod consistency;

fn metadata(title: &str) -> Value {
    json!({"title":title, "tags":[title], "uses":[], "collections":[], "body":format!("{title} body")})
}

fn version(endpoint: &str, parent: Option<&str>, origin: &str, item: &str, title: &str) -> Value {
    json!({"id":endpoint.split_once('@').unwrap().1, "parent":parent, "snapshot":metadata(title),
        "file":{"ref":endpoint,"originRef":origin,"objectId":item,"sha256":sha(item.as_bytes()),
                "filename":"footage.png","registrationKey":item}})
}

fn manifest() -> Value {
    let mut v1 = version("42@v1", None, "42@v1", "FIRST", "first");
    v1["snapshotBasis"] = json!("legacy-record");
    json!({"schemaVersion":2, "libraryId":"fixture","idHighWater":74,"receipts":{},"cardPlans":{},
    "currentByLineage":{"42":"74@v5"},
    "resources":[
        {"id":"42","lineageId":"42","title":"second","tags":["second"],"versions":[v1,
            version("42@v2",Some("42@v1"),"42@v1","FIRST","second")]},
        {"id":"73","lineageId":"42","title":"fourth","versions":[
            version("73@v3",Some("42@v2"),"42@v1","FIRST","third"),
            version("73@v4",Some("73@v3"),"73@v4","OTHER","fourth")]},
        {"id":"74","lineageId":"42","title":"fifth","versions":[
            version("74@v5",Some("73@v4"),"74@v5","LAST","fifth")]},
        {"id":"pack","lineageId":"pack","title":"Frozen","versions":[
            {"id":"v1","parent":null,"snapshot":metadata("Frozen"),"pack":[
                {"id":"first-use","target":"42@v1","sha256":sha(b"FIRST")},
                {"id":"other-use","target":"73@v4","sha256":sha(b"OTHER")}]}
        ]}
    ],"relations":[
        {"id":"take","from":"42@v1","to":"source","terminal":true,"type":"input","evidence":"session-7"},
        {"id":"user","from":"pack@v1","to":"42@v1","type":"reference"}
    ]})
}

fn fixture(manifest: &Value) -> Fixture {
    let f = Fixture::new();
    f.fixed(manifest);
    for item in ["FIRST", "OTHER", "LAST", "AUX", "MASK1", "MASK2"] {
        let mut p = f.probe.borrow_mut();
        let path = p.path.join(format!("{item}.png"));
        fs::write(&path, item).unwrap();
        p.items
            .push(json!({"id":item,"tags":[],"filePath":path,"noThumbnail":true}));
    }
    f
}

#[test]
fn exact_queries_keep_version_metadata_and_requested_fetch_identity() {
    let f = fixture(&manifest());
    let query = |args: &[&str]| eagle_query_probe(&f.reopen_fixed(), args).unwrap();
    let cache = f.tmp.path().join("fetch");
    for (endpoint, title, item, current) in [
        ("42@v1", "first", "FIRST", false),
        ("42@v2", "second", "FIRST", false),
        ("73@v3", "third", "FIRST", false),
        ("73@v4", "fourth", "OTHER", false),
        ("74@v5", "fifth", "LAST", true),
    ] {
        let result = query(&["show", endpoint]);
        let selected = &result["selected"];
        assert_eq!(selected["ref"], endpoint);
        assert_eq!(selected["snapshot"], metadata(title));
        assert_eq!(selected["current"], current);
        assert_eq!(result["resource"]["title"], title);
        assert_eq!(result["resource"]["versions"].as_array().unwrap().len(), 1);
        assert_eq!(
            selected.get("snapshotBasis").and_then(Value::as_str),
            (endpoint == "42@v1").then_some("legacy-record")
        );
        let hits = query(&["show", "--query", &format!("{title} body"), "--tag", title]);
        assert_eq!(hits["hits"].as_array().unwrap().len(), 1);
        assert_eq!(hits["hits"][0]["ref"], endpoint);
        let fetch = query(&["fetch", endpoint, "--cache-dir", cache.to_str().unwrap()]);
        assert_eq!(fetch["ref"], endpoint);
        assert_eq!(fetch["sha256"], sha(item.as_bytes()));
        assert_eq!(
            fs::read(fetch["path"].as_str().unwrap()).unwrap(),
            item.as_bytes()
        );
    }
    let pack = query(&["show", "pack@v1"]);
    assert_eq!(pack["selected"].get("current"), Some(&Value::Null));
    assert_eq!(
        pack["references"][0]["members"],
        json!(["pack@v1/first-use", "pack@v1/other-use"])
    );
    let fetch = query(&[
        "fetch",
        "pack@v1/first-use",
        "--cache-dir",
        cache.to_str().unwrap(),
    ]);
    assert_eq!(fetch["ref"], "pack@v1/first-use");
    assert_eq!(fetch["sha256"], sha(b"FIRST"));
    assert_eq!(fs::read(fetch["path"].as_str().unwrap()).unwrap(), b"FIRST");
}

#[test]
fn reused_provenance_does_not_move_lineage_or_reverse_selections() {
    let f = fixture(&manifest());
    let trace = |endpoint, kind, direction| {
        eagle_query_probe(
            &f.reopen_fixed(),
            &["trace", endpoint, "--type", kind, "--direction", direction],
        )
        .unwrap()["edges"]
            .clone()
    };
    for successor in ["42@v2", "73@v3"] {
        let input = trace(successor, "input", "upstream");
        assert_eq!(input.as_array().unwrap().len(), 1);
        assert_eq!(input[0]["from"], "42@v1");
        assert_eq!(input[0]["evidence"], "session-7");
        assert_eq!(trace(successor, "reference", "downstream"), json!([]));
        assert_eq!(trace(successor, "member", "downstream"), json!([]));
    }
    assert_eq!(trace("73@v4", "input", "upstream"), json!([]));
    assert_eq!(
        trace("73@v3", "version-parent", "upstream")[0]["to"],
        "42@v2"
    );
    assert_eq!(
        trace("42@v1", "reference", "downstream")[0]["from"],
        "pack@v1"
    );
    assert_eq!(
        trace("42@v1", "member", "downstream")[0]["from"],
        "pack@v1/first-use"
    );
}

#[test]
fn partial_member_replacement_keeps_sibling_provenance_and_order() {
    let mut index = manifest();
    // Same resource ID across two multi-file versions. Only the mask changed.
    for (i, mask) in ["MASK1", "MASK2"].into_iter().enumerate() {
        let endpoint = format!("42@v{}", i + 1);
        let origin = format!("{endpoint}#mask");
        let v = &mut index["resources"][0]["versions"][i];
        v["members"] = json!([
            {"id":"mask","ref":origin,"originRef":origin,
                "objectId":mask,"registrationKey":format!("mask-{i}"),"sha256":sha(mask.as_bytes())},
            {"id":"aux","ref":format!("{endpoint}#aux"),"originRef":"42@v1#aux",
                "objectId":"AUX","registrationKey":"aux","sha256":sha(b"AUX")}
        ]);
    }
    index["relations"].as_array_mut().unwrap().extend(["aux","mask"].map(|id|
        json!({"id":id,"from":format!("42@v1#{id}"),"to":"source","terminal":true,"type":"evidence"})));
    let f = fixture(&index);
    let query = |args: &[&str]| eagle_query_probe(&f.reopen_fixed(), args).unwrap();
    let detail = query(&["show", "42@v2"]);
    assert_eq!(
        detail["references"][0]["members"],
        json!(["42@v2/main", "42@v2/mask", "42@v2/aux"])
    );
    let evidence = query(&["trace", "42@v2", "--include-members", "--type", "evidence"]);
    assert_eq!(evidence["edges"].as_array().unwrap().len(), 1);
    assert_eq!(evidence["edges"][0]["from"], "42@v1/aux");
    let cache = f.tmp.path().join("copies");
    for (id, bytes) in [("aux", b"AUX".as_slice()), ("mask", b"MASK2".as_slice())] {
        let endpoint = format!("42@v2/{id}");
        let result = query(&["fetch", &endpoint, "--cache-dir", cache.to_str().unwrap()]);
        assert_eq!(result["ref"], endpoint);
        assert_eq!(result["sha256"], sha(bytes));
        assert_eq!(fs::read(result["path"].as_str().unwrap()).unwrap(), bytes);
    }
}

#[test]
fn long_lineage_reads_the_requested_snapshot_without_loading_other_media() {
    let mut versions = Vec::new();
    for n in 1..=256 {
        let endpoint = format!("42@v{n}");
        let parent = (n > 1).then(|| format!("42@v{}", n - 1));
        let mut v = version(
            &endpoint,
            parent.as_deref(),
            "42@v1",
            "FIRST",
            &format!("title-{n}"),
        );
        v["snapshot"]["body"] = json!(format!("body-{n}"));
        versions.push(v);
    }
    let mut index = manifest();
    index["resources"] =
        json!([{"id":"42","lineageId":"42","title":"title-256","versions":versions}]);
    index["currentByLineage"] = json!({"42":"42@v256"});
    index["relations"] = json!([]);
    let f = Fixture::new();
    f.fixed(&index);
    let result = eagle_query_probe(&f.reopen_fixed(), &["show", "42@v137"]).unwrap();
    assert_eq!(result["selected"]["snapshot"]["title"], "title-137");
    assert_eq!(result["selected"]["snapshot"]["body"], "body-137");
    assert_eq!(result["selected"]["current"], false);
    assert_eq!(result["selected"]["parent"], "42@v136");
    assert_eq!(result["resource"]["versions"].as_array().unwrap().len(), 1);
    assert!(
        f.probe
            .borrow()
            .gets
            .iter()
            .all(|get| get["ids"] == json!(["FIXED"]))
    );
}

#[test]
fn malformed_version_or_original_cannot_be_used_as_history() {
    for (path, value, reason) in [
        (
            "/resources/0/versions/1/file/originRef",
            json!("42@missing"),
            "originRef",
        ),
        (
            "/resources/0/versions/1/file/registrationKey",
            json!("different"),
            "originRef",
        ),
        (
            "/resources/0/versions/1/parent",
            json!("pack@v1"),
            "lineage",
        ),
        ("/resources/0/versions/0/parent", json!("42@v2"), "cycle"),
        ("/currentByLineage/42", json!("pack@v1"), "currentByLineage"),
        (
            "/resources/0/versions/0/snapshot/tags",
            Value::Null,
            "snapshot",
        ),
    ] {
        let mut index = manifest();
        *index.pointer_mut(path).unwrap() = value;
        let err = super::super::super::projection::project_manifest(&index, "fixture", "rev")
            .err()
            .unwrap();
        assert!(err.contains(reason), "{path}: {err}");
    }
}
