use super::*;

#[test]
fn decision_cli_preflight_rename_and_discard_are_real_transactions() {
    let (dir, _root) = fixture();
    commit_fixture(dir.path());
    let invoke = |yaml: &str, preflight: bool| {
        decision_batch(
            dir.path(),
            yaml,
            if preflight { "--preflight" } else { "--apply" },
        )
    };
    let index = dir.path().join("decisions/decision-index.json");
    let index_before = std::fs::read(&index).unwrap();
    let rename = "operations:\n  - action: rename\n    selector: original\n    to: renamed\n";
    let before = std::fs::read(dir.path().join("decisions/original.md")).unwrap();
    let pre = invoke(rename, true);
    assert!(
        pre.status.success(),
        "{}",
        String::from_utf8_lossy(&pre.stderr)
    );
    let preview: serde_json::Value = serde_json::from_slice(&pre.stdout).unwrap();
    assert_eq!(preview["ok"], true);
    assert_eq!(
        preview["result"]["operations"][0]["result"]["plannedIndexChange"],
        true
    );
    assert_eq!(
        preview["result"]["operations"][0]["result"]["oldName"],
        "original"
    );
    assert_eq!(
        preview["result"]["operations"][0]["result"]["newName"],
        "renamed"
    );
    assert_eq!(
        preview["result"]["operations"][0]["result"]["affectedCandidateRelationCount"],
        0
    );
    assert_eq!(
        preview["result"]["operations"][0]["result"]["affectedEstablishedRelationCount"],
        0
    );
    assert_eq!(
        preview["result"]["operations"][0]["result"]["planOutcome"],
        "preflight"
    );
    assert_eq!(
        preview["result"]["operations"][0]["result"]["indexPath"],
        "decisions/decision-index.json"
    );
    assert!(
        preview["result"]["operations"][0]["result"]["plannedSourcePaths"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "decisions/renamed.md")
    );
    assert_eq!(
        std::fs::read(dir.path().join("decisions/original.md")).unwrap(),
        before
    );
    assert!(!dir.path().join("decisions/renamed.md").exists());
    assert_eq!(std::fs::read(&index).unwrap(), index_before);

    let deny = |yaml: &str, confirmation: &str| {
        let output = invoke(yaml, false);
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(1), "{value}");
        let row = &value["result"]["operations"][0];
        assert_eq!(row["status"], "failed");
        assert_eq!(row["result"]["committed"], false);
        assert!(
            row["diagnostics"].as_array().unwrap().iter().any(|d| {
                d["recovery"]
                    .as_str()
                    .is_some_and(|text| text.contains(confirmation))
            }),
            "{value}"
        );
    };
    deny(rename, "rename_recorded_decision");
    assert_eq!(std::fs::read(&index).unwrap(), index_before);
    assert_eq!(
        std::fs::read(dir.path().join("decisions/original.md")).unwrap(),
        before
    );
    assert!(!dir.path().join("decisions/renamed.md").exists());

    let actual = invoke(
        &format!("{rename}    rename_recorded_decision: true\n"),
        false,
    );
    assert!(
        actual.status.success(),
        "{} {}",
        String::from_utf8_lossy(&actual.stdout),
        String::from_utf8_lossy(&actual.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&actual.stdout).unwrap();
    assert_eq!(json["ok"], true);
    assert_eq!(json["result"]["operations"][0]["result"]["changed"], true);
    assert_eq!(json["result"]["operations"][0]["result"]["committed"], true);
    assert_eq!(
        json["result"]["operations"][0]["result"]["oldName"],
        "original"
    );
    assert_eq!(
        json["result"]["operations"][0]["result"]["newName"],
        "renamed"
    );
    assert_eq!(
        json["result"]["operations"][0]["result"]["planOutcome"],
        "ready"
    );
    assert_eq!(
        json["result"]["operations"][0]["result"]["indexChanged"],
        true
    );
    assert_eq!(
        json["result"]["operations"][0]["result"]["indexPath"],
        "decisions/decision-index.json"
    );
    assert!(
        json["result"]["operations"][0]["result"]["sourcePaths"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "decisions/renamed.md")
    );
    assert!(!dir.path().join("decisions/original.md").exists());
    assert!(dir.path().join("decisions/renamed.md").exists());
    commit_baseline(dir.path());
    let renamed = dir.path().join("decisions/renamed.md");
    let renamed_bytes = std::fs::read(&renamed).unwrap();
    let index_after_rename = std::fs::read(&index).unwrap();
    let delete = "operations:\n  - action: discard\n    selector: renamed\n";
    deny(delete, "delete_recorded");
    assert_eq!(std::fs::read(&index).unwrap(), index_after_rename);
    assert_eq!(std::fs::read(&renamed).unwrap(), renamed_bytes);

    let discard = invoke(&format!("{delete}    delete_recorded: true\n"), false);
    assert!(
        discard.status.success(),
        "{} {}",
        String::from_utf8_lossy(&discard.stdout),
        String::from_utf8_lossy(&discard.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&discard.stdout).unwrap();
    assert_eq!(json["ok"], true);
    assert_eq!(json["result"]["operations"][0]["result"]["committed"], true);
    assert!(!dir.path().join("decisions/renamed.md").exists());
}
