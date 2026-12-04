//! Eagle write-to-query regressions.

use super::*;
mod successors;

#[test]
fn show_matches_pinned_body_and_structured_fields_without_original_lookups() {
    let f = Fixture::writable_fixed(json!([
        {"id":"collection", "kind":"collection", "title":"Examples", "body":"正文独有词"},
        {"id":"clip", "title":"Shared clue", "body":"正文独有词 Shared clue",
            "tags":["shared clue"], "versions":[{"id":"v1","file":{
                "ref":"clip@v1","objectId":"UNAVAILABLE","sha256":"a".repeat(64),
                "registrationKey":"original","filename":"actual-original.mp4"
            }}]
        },
        {"id":"older","title":"Older resource","versions":[{"id":"v1"}]}
    ]));
    let adapter = f.reopen_fixed();
    let body = eagle_query_probe(&adapter, &["show", "--query", "正文独有词"]).unwrap();
    assert_eq!(body["total"], 2, "{body}");
    assert_eq!(body["coverage"], "index");
    assert_eq!(body["freshness"], "current-index");
    assert_eq!(
        body["hits"],
        json!([
            {"id":"clip","ref":"clip@v1","fields":["body"]},
            {"id":"collection","ref":"collection","fields":["body"]}
        ])
    );
    assert_eq!(
        eagle_query_probe(&adapter, &["show", "--query", "正文独有词", "--body"]).unwrap(),
        body
    );
    let combined = show_probe(&adapter, "SHARED CLUE").unwrap();
    assert_eq!(
        combined["hits"],
        json!([
            {"id":"clip","ref":"clip@v1","fields":["body","tags","title"]}
        ])
    );
    assert_eq!(
        show_probe(&adapter, "actual-original.mp4").unwrap()["hits"],
        json!([{"id":"clip","ref":"clip@v1","fields":["filename"]}])
    );
    let p = f.probe.borrow();
    assert!(!p.gets.is_empty());
    assert!(
        p.gets.iter().all(|get| get["ids"] == json!(["FIXED"])),
        "{:?}",
        p.gets
    );
}

#[test]
fn corrected_version_trace_keeps_direct_lineage_separate_from_preview_member_inputs() {
    let f = Fixture::new();
    f.fixed(&write::migration_baseline(&json!({
        "schemaVersion":1,"libraryId":"fixture",
        "resources":[
            {"id":"take","title":"Recorded take","versions":[{"id":"raw"},{"id":"corrected","members":[
                {"id":"preview-1","ref":"take@corrected#preview-1","objectId":"FRAME",
                    "sha256":"a".repeat(64),"registrationKey":"frame"}
            ]}]},
            {"id":"derived-preview","title":"Derived preview","versions":[{"id":"v1"}]}
        ],
        "relations":[
            {"id":"correction-parent","from":"take@corrected","to":"take@raw","type":"version-parent"},
            {"id":"correction-input","from":"take@corrected","to":"take@raw","type":"input","role":"footage","order":1},
            {"id":"frame-input","from":"take@corrected#preview-1","to":"take@raw","type":"input","role":"footage","order":1},
            {"id":"direct-preview","from":"derived-preview@v1","to":"take@corrected","type":"preview-of"}
        ]
    })).unwrap());
    let adapter = f.reopen_fixed();
    let trace = |args: &[&str]| eagle_query_probe(&adapter, args).unwrap();
    let ids = |result: Value| -> Vec<String> {
        result["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|edge| edge["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        ids(trace(&["trace", "take@corrected"])),
        ["correction-input", "correction-parent"]
    );
    assert_eq!(
        ids(trace(&[
            "trace",
            "take@corrected",
            "--type",
            "version-parent"
        ])),
        ["correction-parent"]
    );
    assert_eq!(
        ids(trace(&["trace", "take@corrected", "--include-members"])),
        ["correction-input", "correction-parent", "frame-input"]
    );
    assert_eq!(
        ids(trace(&[
            "trace",
            "take@corrected/preview-1",
            "--type",
            "input"
        ])),
        ["frame-input"]
    );
    let downstream = trace(&["trace", "take@corrected", "--direction", "downstream"]);
    assert_eq!(ids(downstream.clone()), ["direct-preview"]);
    assert_eq!(downstream["edges"][0]["downstreamDepth"], 1);
    assert_eq!(downstream["edges"][0]["to"], "take@corrected");
}

fn owned_images(digest: &str) -> Value {
    json!({"schemaVersion":2,"libraryId":"fixture","idHighWater":0,"receipts":{},
    "currentByLineage":{"R":"R@v1"},"relations":[],
    "resources":[{"id":"R","lineageId":"R","title":"Owned images","versions":[{
        "id":"v1","parent":null,
        "snapshot":{"title":"Owned images","tags":[],"collections":[],"uses":[],"body":""},
        "file":{"ref":"R@v1","originRef":"R@v1","objectId":"MAIN","registrationKey":"main",
                "filename":"unique-file-name.png","sha256":digest},
        "members":[{"id":"mask","ref":"R@v1#mask","originRef":"R@v1#mask","objectId":"MASK",
                    "registrationKey":"mask","filename":"matte-only.png","sha256":digest}]
    }]}]})
}

#[test]
fn member_filename_hit_is_exact_even_when_main_and_member_bytes_match() {
    let f = Fixture::new();
    f.fixed(&owned_images(&sha(b"same registered content")));
    let fresh = f.reopen_fixed();
    for (probe, reference) in [
        ("unique-file-name.png", "R@v1/main"),
        ("MATTE-ONLY.png", "R@v1/mask"),
    ] {
        let result = show_probe(&fresh, probe).unwrap();
        assert_eq!(result["total"], 1, "{result}");
        assert_eq!(result["hits"].as_array().unwrap().len(), 1, "{result}");
        assert_eq!(result["hits"][0]["ref"], reference, "{result}");
        assert_eq!(result["hits"][0]["fields"], json!(["filename"]), "{result}");
    }
}

#[test]
fn frozen_pack_preserves_member_order_and_verifies_target_originals() {
    let f = Fixture::new();
    let original = b"registered bytes";
    let digest = sha(original);
    let index = f.fixed(&owned_images(&digest));
    let index_bytes = fs::read(&index).unwrap();
    let main = {
        let mut p = f.probe.borrow_mut();
        p.save_replacement_without_receipt = true;
        for id in ["MAIN", "MASK"] {
            let path = p.path.join(format!("{id}.png"));
            fs::write(&path, original).unwrap();
            p.items.push(json!({"id":id,"tags":[],"filePath":path}));
        }
        p.path.join("MAIN.png")
    };
    let op: Operation = serde_json::from_value(json!({
        "action":"pack-create","ref":"P@v1","title":"Frozen images","members":[
            {"id":"z-mask","target":"R@v1/mask"},
            {"id":"a-main","target":"R@v1/main"}
        ]
    }))
    .unwrap();
    let mut next = f.reopen_fixed();
    let plan = next.prepare(&op, None).unwrap();
    let (_, _, fields) = next.preview_fields(&plan).unwrap();
    assert_eq!(
        fields["members"],
        json!([
            {"id":"z-mask","target":"R@v1#mask","sha256":digest},
            {"id":"a-main","target":"R@v1#main","sha256":digest}
        ])
    );
    fs::write(main, b"tampered pack target").unwrap();
    assert!(
        next.prepare(&op, None)
            .err()
            .unwrap()
            .to_string()
            .contains("FINGERPRINT_MISMATCH")
    );
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (0, 0));
    assert_eq!(fs::read(index).unwrap(), index_bytes);
}

#[test]
fn stored_edges_and_frozen_members_keep_an_explicit_main_endpoint() {
    let digest = "a".repeat(64);
    let manifest = json!({
        "resources": [
            {"id":"R","title":"Owned images","versions":[{"id":"v1",
                "file":{"ref":"R@v1","objectId":"ORIGINAL","sha256":digest,"registrationKey":"main"},
                "members":[{"id":"mask","ref":"R@v1#mask","objectId":"MASK",
                    "sha256":"b".repeat(64),"registrationKey":"mask"}]
            }]},
            {"id":"P","title":"Frozen images","versions":[{"id":"v1","pack":[{"id":"frame","target":"R@v1#main","sha256":digest}]}]}
        ],
        "relations": [
            {"id":"from-main","from":"R@v1#main","to":"R@v1/mask","type":"reference"},
            {"id":"to-main","from":"R@v1/mask","to":"R@v1/main","type":"reference"},
            {"id":"whole","from":"R@v1","to":"R@v1/mask","type":"reference"}
        ]
    });
    let snapshot =
        super::super::projection::project_manifest(&manifest, "fixture", "test").unwrap();
    let endpoints: Vec<_> = snapshot
        .edges
        .iter()
        .map(|edge| (edge.from.as_str(), edge.to.as_deref().unwrap()))
        .collect();
    assert_eq!(
        endpoints,
        [
            ("R@v1/main", "R@v1/mask"),
            ("R@v1/mask", "R@v1/main"),
            ("R@v1", "R@v1/mask"),
            ("P@v1/frame", "R@v1/main"),
        ]
    );
}
