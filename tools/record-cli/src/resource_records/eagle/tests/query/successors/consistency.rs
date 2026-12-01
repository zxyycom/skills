use super::*;
use crate::resource_records::eagle::projection::project_manifest;

#[test]
fn one_registered_original_cannot_claim_two_origins() {
    let mut index = manifest();
    index["resources"][0]["versions"][1]["file"]["originRef"] = json!("42@v2");
    let err = project_manifest(&index, "fixture", "rev")
        .err()
        .expect("a second self-claim must not erase historical inputs");
    assert!(
        err.contains("originRef") && err.contains("42@v1") && err.contains("42@v2"),
        "{err}"
    );

    // Identical bytes in an independently registered original do not establish reuse.
    let file = &mut index["resources"][0]["versions"][1]["file"];
    file["objectId"] = json!("INDEPENDENT");
    file["registrationKey"] = json!("new-registration");
    project_manifest(&index, "fixture", "rev").unwrap();
}

#[test]
fn declared_parent_and_stored_parent_must_agree() {
    let mut index = manifest();
    let relation = |id, to| json!({"id":id,"from":"73@v3","type":"version-parent","to":to});
    index["relations"] = json!([relation("consistent", "42@v2")]);
    let snapshot = project_manifest(&index, "fixture", "rev").unwrap();
    let parents: Vec<_> = snapshot
        .edges
        .iter()
        .filter(|e| e.from == "73@v3" && e.kind == "version-parent")
        .collect();
    assert_eq!(parents.len(), 1);
    assert_eq!(parents[0].id.as_deref(), Some("consistent"));
    index["relations"]
        .as_array_mut()
        .unwrap()
        .push(relation("contradiction", "42@v1"));
    let err = project_manifest(&index, "fixture", "rev")
        .err()
        .expect("conflicting explicit parent must not be projected");
    assert!(
        err.contains("version-parent") && err.contains("73@v3"),
        "{err}"
    );
    // A migrated snapshot with no declared parent keeps its stored historical edges.
    index["resources"][1]["versions"][0]["parent"] = Value::Null;
    index["resources"][1]["versions"][0]["snapshotBasis"] = json!("legacy-record");
    let legacy = project_manifest(&index, "fixture", "rev").unwrap();
    assert_eq!(
        legacy
            .edges
            .iter()
            .filter(|e| e.from == "73@v3" && e.kind == "version-parent")
            .count(),
        2
    );
}

#[test]
fn inherited_terminal_evidence_respects_unique_node_budget() {
    let index = manifest();
    let f = fixture(&index);
    let trace = |anchor, limit| {
        eagle_query_probe(
            &f.reopen_fixed(),
            &["trace", anchor, "--type", "input", "--max-nodes", limit],
        )
        .unwrap()
    };
    let limited = trace("73@v3", "1");
    assert_eq!(limited["edges"], json!([]));
    assert_eq!(limited["nodes"], 1);
    assert_eq!(limited["truncated"], true);
    let exact = trace("73@v3", "2");
    assert_eq!(exact["edges"][0]["from"], "42@v1");
    assert_eq!(exact["unexpandedTerminals"], 1);
    assert_eq!(exact["nodes"], 2);
    assert_eq!(exact["truncated"], false);
    // A terminal label is not a registered graph node; a direct anchor costs only itself.
    let direct = trace("42@v1", "1");
    assert_eq!(direct["nodes"], 1);
    assert_eq!(direct["edges"].as_array().unwrap().len(), 1);
    assert_eq!(direct["truncated"], false);
}
