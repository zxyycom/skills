//! Differential evidence for retained short commands and their YAML actions.

use super::*;

#[test]
fn decision_mark_aligned_requires_explicit_missing_index_recovery() {
    let yaml = "operations: [{action: mark-aligned, selector: original}]";
    let mut results = Vec::new();
    for batched in [false, true] {
        let (dir, _) = fixture();
        let base = dir.path().join("decisions");
        let before = std::fs::read(base.join("original.md")).unwrap();
        let index_path = base.join("decision-index.json");
        std::fs::remove_file(&index_path).unwrap();
        let mark = || {
            if batched {
                decision_batch(dir.path(), yaml, "--apply")
            } else {
                decision_cli(dir.path(), &["mark-aligned", "original"])
                    .output()
                    .unwrap()
            }
        };
        let missing = mark();
        let response: serde_json::Value = serde_json::from_slice(&missing.stdout).unwrap();
        assert_eq!(missing.status.code(), Some(1), "{response}");
        let failure = if batched {
            &response["result"]["operations"][0]
        } else {
            &response
        };
        assert_eq!(failure["error"]["code"], "index-missing");
        assert_eq!(std::fs::read(base.join("original.md")).unwrap(), before);
        assert!(!index_path.exists());
        let sync = decision_cli(dir.path(), &["sync-index"]).output().unwrap();
        assert!(
            sync.status.success(),
            "{}",
            String::from_utf8_lossy(&sync.stdout)
        );

        let marked = mark();
        let response: serde_json::Value = serde_json::from_slice(&marked.stdout).unwrap();
        assert_eq!(marked.status.code(), Some(0), "{response}");
        let result = if batched {
            &response["result"]["operations"][0]["result"]
        } else {
            &response["result"]
        };
        assert_eq!(result["committed"], true);
        assert_eq!(
            result["affectedIds"],
            serde_json::json!(["261106-original"])
        );
        let bytes = std::fs::read(&index_path).unwrap();
        let index = index::parse_index(&bytes, &Definition).unwrap();
        assert_eq!(
            index.index().entries["261106-original"].alignment,
            "aligned"
        );
        results.push((
            result.clone(),
            bytes,
            std::fs::read(base.join("original.md")).unwrap(),
        ));
    }
    assert_eq!(results[0], results[1]);
}

#[test]
fn decision_archive_batch_and_short_command_share_history_gate_and_effects() {
    let mut results = Vec::new();
    for batched in [false, true] {
        let (dir, _) = fixture();
        let base = dir.path().join("decisions");
        let original_path = base.join("original.md");
        let archive_path = base.join("archive/original.md");
        let index_path = base.join("decision-index.json");
        let original = std::fs::read(&original_path).unwrap();
        let index_before = std::fs::read(&index_path).unwrap();
        initialize_git(dir.path());
        git(
            dir.path(),
            &[
                "commit",
                "--no-gpg-sign",
                "--allow-empty",
                "-qm",
                "baseline",
            ],
        );
        let run = |confirmed: bool| {
            if batched {
                return decision_batch(
                    dir.path(),
                    &format!(
                        "operations: [{{action: archive, selectors: [original], keep_unrecorded_history: {confirmed}}}]"
                    ),
                    "--apply",
                );
            }
            let mut cmd = decision_cli(dir.path(), &["archive", "original"]);
            if confirmed {
                cmd.arg("--keep-unrecorded-history");
            }
            cmd.output().unwrap()
        };

        let denied = run(false);
        let response: serde_json::Value = serde_json::from_slice(&denied.stdout).unwrap();
        assert_eq!(denied.status.code(), Some(1), "{response}");
        let denied = if batched {
            &response["result"]["operations"][0]
        } else {
            &response
        };
        let diagnostics = denied["diagnostics"].as_array().unwrap();
        assert!(
            diagnostics.iter().any(|d| {
                d["code"] == "decision-records.unrecorded-history"
                    && d["reason"]
                        .as_str()
                        .is_some_and(|reason| reason.contains("261106-original"))
            }),
            "{response}"
        );
        assert_eq!(std::fs::read(&original_path).unwrap(), original);
        assert_eq!(std::fs::read(&index_path).unwrap(), index_before);
        assert!(!archive_path.exists());

        let archived = run(true);
        let response: serde_json::Value = serde_json::from_slice(&archived.stdout).unwrap();
        assert_eq!(archived.status.code(), Some(0), "{response}");
        let result = if batched {
            &response["result"]["operations"][0]["result"]
        } else {
            &response["result"]
        };
        assert_eq!(result["committed"], true);
        assert_eq!(
            result["affectedIds"],
            serde_json::json!(["261106-original"])
        );
        assert!(!original_path.exists());
        let index_bytes = std::fs::read(&index_path).unwrap();
        let index = index::parse_index(&index_bytes, &Definition).unwrap();
        let entry = &index.index().entries["261106-original"];
        assert_eq!(entry.status, "archived");
        assert_eq!(entry.source_path, "archive/original.md");
        results.push((
            result.clone(),
            std::fs::read(&archive_path).unwrap(),
            index_bytes,
        ));
    }
    assert_eq!(results[0], results[1]);
}
