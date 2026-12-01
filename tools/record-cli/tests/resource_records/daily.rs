use super::*;

const ORIGINAL: &[u8] = b"synthetic original bytes";
const OTHER: &[u8] = b"synthetic unrelated take";

fn exact_files_fixture() -> tempfile::TempDir {
    use sha2::{Digest, Sha256};

    let d = fixture();
    let p = d.path();
    fs::create_dir(p.join("assets")).unwrap();
    fs::write(p.join("assets/alpha-original.png"), ORIGINAL).unwrap();
    fs::write(p.join("assets/beta-original.png"), OTHER).unwrap();
    write(
        p,
        "take",
        &format!(
            r#"---
schemaVersion: 1
kind: resource
id: take
title: A Different Title
collection: root
tags: [keep, synthetic]
versions:
  - id: v1
    files:
      - id: image
        role: primary
        sha256: {:x}
        locations: [{{kind: workspace, path: assets/alpha-original.png}}]
    members: []
  - id: v2
    files:
      - id: image
        role: primary
        sha256: {:x}
        locations: [{{kind: workspace, path: assets/beta-original.png}}]
    parents: [{{resource: take, version: v1}}]
    members: []
---
"#,
            Sha256::digest(ORIGINAL),
            Sha256::digest(OTHER),
        ),
    );
    write(
        p,
        "frozen",
        r#"---
schemaVersion: 1
kind: resource
id: frozen
title: Frozen selections
collection: root
versions:
  - id: v1
    files: []
    members:
      - id: shot
        target: {resource: take, version: v1, member: image}
        role: basis
---
"#,
    );
    successful_result(p, &["maintenance", "rebuild-index", "--apply"]);
    d
}

#[test]
fn indexed_show_combines_filters_and_attributes_exact_hits_without_reading_cards() {
    let d = exact_files_fixture();
    let p = d.path();
    let title = successful_result(
        p,
        &["show", "--query", "different title", "--tag", "synthetic"],
    );
    assert_eq!(title["total"], 1);
    assert!(
        title["hits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["ref"] == "take@v1"
                && hit["fields"].as_array().unwrap().contains(&"title".into()))
    );
    fs::remove_file(p.join("resources/records/take.md")).unwrap();
    let indexed = successful_result(
        p,
        &[
            "show",
            "--query",
            "ALPHA-ORIGINAL.png",
            "--tag",
            "keep",
            "--tag",
            "synthetic",
            "--collection",
            "root",
            "--descendants",
            "--kind",
            "resource",
            "--limit",
            "1",
        ],
    );
    let hits = indexed["hits"].as_array().unwrap();
    assert_eq!(indexed["total"], 1);
    assert_eq!(hits.len(), 1, "{indexed}");
    assert_eq!(hits[0]["ref"], "take@v1");
    assert!(
        hits[0]["fields"]
            .as_array()
            .unwrap()
            .contains(&"filename".into())
    );
    assert!(indexed["revision"].as_str().unwrap().starts_with("sha256:"));
    assert_eq!(
        successful_result(
            p,
            &[
                "show",
                "--query",
                "alpha-original.png",
                "--tag",
                "keep",
                "--tag",
                "unmatched",
            ]
        )["total"],
        0,
    );
    assert_error(p, &["show", "take@v1"], 1, &["take.md"]);
}

#[test]
fn show_exact_references_can_be_passed_unchanged_to_fetch_and_yaml() {
    let fixture = exact_files_fixture();
    let p = fixture.path();
    let detail = successful_result(p, &["show", "take"]);
    assert_eq!(detail["references"][0]["ref"], "take@v1");
    assert_eq!(
        detail["references"][0]["members"],
        serde_json::json!(["take@v1/main", "take@v1/image"])
    );
    let whole = detail["references"][0]["ref"].as_str().unwrap();
    let main = detail["references"][0]["members"][0].as_str().unwrap();
    let member = detail["references"][0]["members"][1].as_str().unwrap();
    assert_eq!(
        successful_result(p, &["show", whole])["selected"]["ref"],
        whole
    );
    assert_eq!(
        successful_result(p, &["show", "take@v1#main"])["selected"]["ref"],
        main
    );
    let cache = p.join("cache");
    let fetched = successful_result(
        p,
        &["fetch", member, "--cache-dir", cache.to_str().unwrap()],
    );
    assert_eq!(
        fs::read(fetched["path"].as_str().unwrap()).unwrap(),
        ORIGINAL
    );

    let request = p.join("edit.yaml");
    fs::write(&request, format!(
        "library_id: fixture\noperations:\n  - {{action: relation-add, id: whole, from: {whole}, to: {main}, type: input, role: basis, order: 1}}\n  - {{action: relation-add, id: main, from: {main}, to: {member}, type: input, role: basis, order: 1}}\n  - {{action: pack-create, ref: new@v1, members: [{{id: image, target: {member}}}, {{id: primary, target: {main}}}]}}\n"
    )).unwrap();
    let preview = successful_result(p, &["batch", "--request-file", request.to_str().unwrap()]);
    assert_eq!(preview["status"], "static-passed");
    assert_eq!(preview["operations"].as_array().unwrap().len(), 3);
}

#[test]
fn yaml_preview_checks_reference_identity_across_separator_spellings() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let request = p.join("request.yaml");
    let preview = ["batch", "--request-file", request.to_str().unwrap()];
    for (second_source, expected) in [
        ("A@v1#main", "conflicting input order"),
        ("A@v1/main#mask", "invalid exact resource reference"),
    ] {
        fs::write(&request, format!(
            "library_id: demo\noperations:\n  - {{action: relation-add, id: first, from: A@v1/main, to: B@v1, type: input, role: basis, order: 1}}\n  - {{action: relation-add, id: second, from: {second_source}, to: C@v1, type: input, role: basis, order: 1}}\n"
        )).unwrap();
        assert_error(p, &preview, 1, &["operation 2", expected]);
    }
}

#[test]
fn exact_fetch_validates_alias_original_and_local_cache_before_publish() {
    use sha2::{Digest, Sha256};

    let d = exact_files_fixture();
    let p = d.path();
    let cache = p.join("cache");
    let cache = cache.to_str().unwrap();
    let fetch = |reference| {
        successful_result(
            p,
            &[
                "fetch",
                reference,
                "--cache-dir",
                cache,
                "--library-id",
                "test-library",
            ],
        )
    };
    let first = fetch("take@v1");
    let copy = Path::new(first["path"].as_str().unwrap());
    assert_eq!(first["ref"], "take@v1");
    assert_eq!(first["sha256"], format!("{:x}", Sha256::digest(ORIGINAL)));
    assert_eq!(first["cacheStatus"], "miss");
    assert_eq!(first["adapter"], "markdown");
    assert_eq!(first["libraryId"], "test-library");
    assert_eq!(fs::read(copy).unwrap(), ORIGINAL);
    let alias = fetch("frozen@v1#shot");
    assert_eq!(alias["ref"], "frozen@v1#shot");
    assert_eq!(alias["cacheStatus"], "hit");
    assert_eq!(alias["path"], first["path"]);
    let main = fetch("take@v1#main");
    assert_eq!(main["ref"], "take@v1#main");
    assert_eq!(main["path"], first["path"]);
    let linked_cache = p.join("linked-cache");
    fs::create_dir(&linked_cache).unwrap();
    fs::hard_link(
        p.join("assets/alpha-original.png"),
        linked_cache.join(copy.file_name().unwrap()),
    )
    .unwrap();
    assert_error(
        p,
        &[
            "fetch",
            "take@v1",
            "--cache-dir",
            linked_cache.to_str().unwrap(),
        ],
        1,
        &["exactly one link"],
    );
    assert_error(
        p,
        &["fetch", "frozen@v1", "--cache-dir", cache],
        1,
        &["select an exact member"],
    );
    assert_error(
        p,
        &["fetch", "take", "--cache-dir", cache],
        2,
        &["expected RESOURCE@VERSION"],
    );
    fs::write(p.join("assets/beta-original.png"), b"changed original").unwrap();
    assert_error(
        p,
        &["fetch", "take@v2", "--cache-dir", cache],
        1,
        &["original SHA-256 mismatch"],
    );
    assert_eq!(
        fs::read_dir(cache).unwrap().count(),
        1,
        "no invalid cache entry"
    );

    assert_eq!(fs::read(copy).unwrap(), ORIGINAL);

    fs::write(copy, b"damaged cache").unwrap();
    assert_error(
        p,
        &["fetch", "take@v1", "--cache-dir", cache],
        1,
        &["cache SHA-256 mismatch"],
    );
    assert_eq!(fs::read(copy).unwrap(), b"damaged cache");

    let card = p.join("resources/records/take.md");
    let edited = fs::read_to_string(&card)
        .unwrap()
        .replace("A Different Title", "Edited title");
    fs::write(card, edited).unwrap();
    assert_error(
        p,
        &["fetch", "frozen@v1/shot", "--cache-dir", cache],
        1,
        &["source revision is stale"],
    );
}

#[test]
fn bidirectional_trace_reports_direct_edges_and_truncation_on_one_revision() {
    let d = exact_files_fixture();
    let p = d.path();
    let v = successful_result(
        p,
        &[
            "trace",
            "take@v1",
            "--direction",
            "both",
            "--type",
            "version-parent",
            "--type",
            "member",
            "--include-members",
        ],
    );
    let edges = v["edges"].as_array().unwrap();
    assert!(
        edges.iter().any(|e| e["from"] == "take@v2"
            && e["to"] == "take@v1"
            && e["downstreamDepth"] == 1
            && e["direct"] == true),
        "{v}"
    );
    assert!(
        edges.iter().any(|e| e["from"] == "frozen@v1/shot"
            && e["to"] == "take@v1/image"
            && e["downstreamDepth"] == 1),
        "{v}"
    );
    let upstream = successful_result(
        p,
        &[
            "trace",
            "frozen@v1/shot",
            "--direction",
            "upstream",
            "--type",
            "member",
        ],
    );
    let upstream_edges = upstream["edges"].as_array().unwrap();
    assert_eq!(upstream_edges.len(), 1, "{upstream}");
    let edge = &upstream_edges[0];
    assert_eq!(edge["type"], "member");
    assert_eq!(edge["from"], "frozen@v1/shot");
    assert_eq!(edge["to"], "take@v1/image");
    assert_eq!(edge["upstreamDepth"], 1);
    assert_eq!(upstream["revision"], v["revision"]);
    let bounded = successful_result(
        p,
        &[
            "trace",
            "take@v1",
            "--direction",
            "both",
            "--type",
            "version-parent",
            "--type",
            "member",
            "--include-members",
            "--max-edges",
            "1",
        ],
    );
    assert_eq!(bounded["edges"].as_array().unwrap().len(), 1);
    assert_eq!(bounded["truncated"], true);
    assert_eq!(bounded["revision"], v["revision"]);
}
