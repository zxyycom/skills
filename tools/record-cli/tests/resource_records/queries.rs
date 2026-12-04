use super::*;

#[test]
fn invalid_sources_do_not_replace_index() {
    let d = fixture();
    let p = d.path();
    assert!(
        run(p, &["maintenance", "rebuild-index", "--apply"])
            .0
            .status
            .success()
    );
    let before = fs::read(p.join("resources/resource-index.json")).unwrap();
    write(
        p,
        "broken",
        "---\nschemaVersion: 1\nkind: collection\nid: root\ntitle: duplicate\n---\n",
    );
    let (o, v) = run(p, &["maintenance", "rebuild-index", "--apply"]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(v["ok"], false);
    assert_eq!(
        before,
        fs::read(p.join("resources/resource-index.json")).unwrap()
    );
}
#[test]
fn stale_detail_does_not_offer_exact_references() {
    let d = fixture();
    let p = d.path();
    successful_result(p, &["maintenance", "rebuild-index", "--apply"]);
    let path = p.join("resources/records/base.md");
    let t = fs::read_to_string(&path).unwrap();
    fs::write(path, t.replace("底图正文", "变更正文")).unwrap();

    let detail = successful_result(p, &["show", "base"]);
    assert_eq!(detail["freshness"], "stale");
    assert!(detail.get("references").is_none(), "{detail}");
}
fn write_collection(p: &Path, id: &str, title: &str, parent: Option<&str>) {
    let parent = parent.map_or_else(String::new, |id| format!("parent: '{id}'\n"));
    write(
        p,
        id,
        &format!(
            "---\nschemaVersion: 1\nkind: collection\nid: '{id}'\ntitle: {title}\n{parent}---\n"
        ),
    );
}

fn plain(p: &Path, args: &[&str]) -> String {
    let output = command(p).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {:?}, {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn list_views_share_one_pagination_window() {
    let d = empty_fixture();
    let p = d.path();
    write_collection(p, "root", "根", None);
    write_collection(p, "child", "子集合", Some("root"));
    write_collection(p, "other", "无关集合", None);
    for (id, collection) in [("pack", "root"), ("base", "child"), ("a-outside", "other")] {
        write(
            p,
            id,
            &format!(
                "---\nschemaVersion: 1\nkind: resource\nid: {id}\ntitle: {id}\ncollection: {collection}\nversions:\n  - id: v1\n    files: []\n    members: []\n    entries: [{{kind: directory, path: assets/{id}}}]\n---\n"
            ),
        );
    }
    successful_result(p, &["maintenance", "rebuild-index", "--apply"]);
    let args = [
        "show",
        "--collection",
        "root",
        "--descendants",
        "--kind",
        "resource",
        "--limit",
        "1",
        "--tree",
    ];
    let text = plain(p, &args);
    let mut lines = text.lines().map(str::trim_start);
    let header = lines.next().unwrap();
    assert!(
        header.split_whitespace().any(|token| token == "total=2"),
        "{text}"
    );
    assert_row_prefix(lines.next(), "[context depth=0] collection root", &text);
    assert_row_prefix(lines.next(), "[context depth=1] collection child", &text);
    assert_row_prefix(lines.next(), "[match depth=2] resource base", &text);
    assert_eq!(lines.next(), None, "{text}");

    let (output, envelope) = run(p, &args);
    assert!(output.status.success(), "{envelope}");
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(envelope["command"], "show");
    assert_eq!(envelope["ok"], true);
    let result = &envelope["result"];
    assert_eq!(result["total"], 2);
    assert_eq!(result["records"].as_array().unwrap().len(), 1);
    assert_eq!(result["records"][0]["id"], "base");
    assert_eq!(result["hits"][0]["ref"], "base@v1");
    assert_eq!(result["truncated"], true);
}

fn assert_row_prefix(row: Option<&str>, expected: &str, text: &str) {
    assert!(
        row.and_then(|row| row.strip_prefix(expected))
            .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with(' ')),
        "expected row {expected:?}, got {row:?}:\n{text}"
    );
}
