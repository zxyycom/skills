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
fn exact_fetch_validates_alias_original_and_local_cache_before_publish() {
    let d = exact_files_fixture();
    let p = d.path();
    let cache = p.join("cache");
    let cache_arg = cache.to_str().unwrap();
    let alias = ["fetch", "frozen@v1#shot", "--cache-dir", cache_arg];
    let fetched = successful_result(p, &alias);
    let copy = Path::new(fetched["path"].as_str().unwrap());
    assert_eq!(fetched["ref"], "frozen@v1#shot");
    assert_eq!(fetched["cacheStatus"], "miss");
    assert_eq!(fs::read(copy).unwrap(), ORIGINAL);

    fs::write(p.join("assets/beta-original.png"), b"changed original").unwrap();
    assert_error(
        p,
        &["fetch", "take@v2", "--cache-dir", cache_arg],
        1,
        &["original SHA-256 mismatch"],
    );
    assert_eq!(
        fs::read_dir(&cache).unwrap().count(),
        1,
        "no invalid cache entry"
    );

    fs::write(copy, b"damaged cache").unwrap();
    assert_error(p, &alias, 1, &["cache SHA-256 mismatch"]);
    assert_eq!(fs::read(copy).unwrap(), b"damaged cache");
}
