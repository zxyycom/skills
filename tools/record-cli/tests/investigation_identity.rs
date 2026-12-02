use record_cli::{
    mutations::identity::investigation::{Action, InvestigationIdentityOperation},
    source::{self, RelativePath},
    transaction,
};
use std::path::Path;
fn commit_fixture(root: &Path, raw: &str, target: &str) {
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(raw),
        root.join(target),
    )
    .unwrap();
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    git(&["init", "-q"]);
    git(&["config", "user.name", "Fixture"]);
    git(&["config", "user.email", "fixture@example.invalid"]);
    git(&["add", "--", target]);
    git(&["commit", "-qm", "fixture"]);
}
fn report(id: &str, resource: bool) -> String {
    format!(
        "---\ntitle: \"Example\"\nid: \"{id}\"\nformedAt: \"2026-11-06T12:00:00Z\"\nquestion: \"Question\"\ntags:\n  - \"example\"\nrelations: []\n---\n\n## 形成时背景\n背景\n\n## 调查目的\n目的\n\n## 调查范围与依据\n依据\n\n## 调查结果与边界\n结果\n{}",
        if resource {
            format!("\n## 随附资源\n- [evidence](./_resources/{id}/nested/file.txt)\n")
        } else {
            String::new()
        }
    )
}
fn op(action: Action) -> InvestigationIdentityOperation {
    InvestigationIdentityOperation {
        collection: RelativePath::new("investigations").unwrap(),
        index_path: RelativePath::new("investigations/investigation-index.json").unwrap(),
        selector: "261106-old".into(),
        action,
    }
}
fn run(
    root: &Path,
    op: &mut InvestigationIdentityOperation,
) -> transaction::TransactionOutcome<record_cli::mutations::identity::investigation::PreparedIdentity>
{
    let root = source::open_root(root).unwrap();
    transaction::run_transaction(&root, op)
}
#[test]
fn candidate_first_collection_rename_discard_and_resources() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("investigations");
    std::fs::create_dir_all(c.join("_resources/261106-old/nested")).unwrap();
    std::fs::write(c.join("_candidate.old"), report("261106-old", true)).unwrap();
    std::fs::write(c.join("_resources/261106-old/nested/file.txt"), b"evidence").unwrap();
    let result = run(
        dir.path(),
        &mut op(Action::Rename {
            target: "new".into(),
            confirm_recorded_report: false,
            confirm_recorded_candidate: false,
        }),
    );
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert!(result.committed);
    assert_eq!(result.value.as_ref().unwrap().impact.resource_references, 1);
    assert_eq!(
        std::fs::read(c.join("_resources/261106-new/nested/file.txt")).unwrap(),
        b"evidence"
    );
    assert!(!c.join("_resources/261106-old").exists());
    assert!(
        std::fs::read_to_string(c.join("_candidate.new"))
            .unwrap()
            .contains("_resources/261106-new/nested/file.txt")
    );
    let mut discard = op(Action::Discard {
        confirm_recorded: false,
        delete_owned_resources: false,
    });
    discard.selector = "261106-new".into();
    let out = run(dir.path(), &mut discard);
    assert!(!out.committed);
    assert!(c.join("_candidate.new").exists());
    discard.action = Action::Discard {
        confirm_recorded: false,
        delete_owned_resources: true,
    };
    let out = run(dir.path(), &mut discard);
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert_eq!(
        out.value.as_ref().unwrap().deleted_resource_ids,
        ["261106-new/nested/file.txt"]
    );
    assert!(!c.join("_candidate.new").exists());
    assert!(!c.join("_resources/261106-new").exists());
    assert!(!c.join("investigation-index.json").exists());
}
#[test]
fn candidate_noop_does_not_validate_incomplete_body_or_touch_unselected_candidate() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("investigations");
    std::fs::create_dir(&c).unwrap();
    let text = "---\ntitle: \"A\"\nid: \"261106-old\"\nformedAt: \"2026-11-06T12:00:00Z\"\nquestion: \"Question\"\ntags:\n  - \"example\"\nrelations: []\n---\n";
    std::fs::write(c.join("_candidate.old"), text).unwrap();
    std::fs::write(c.join("_candidate.other"), "garbage").unwrap();
    let out = run(
        dir.path(),
        &mut op(Action::Rename {
            target: "old".into(),
            confirm_recorded_report: false,
            confirm_recorded_candidate: false,
        }),
    );
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert!(!out.changed);
    assert_eq!(
        std::fs::read_to_string(c.join("_candidate.old")).unwrap(),
        text
    );
}
fn publish_fixture(c: &Path, reports: &[(&str, &str, String)]) {
    use record_cli::{
        domains::investigation::{self, Definition},
        index::{self, IndexV4, Revision},
        source_revision::{self, Domain},
    };
    let mut entries = std::collections::BTreeMap::new();
    let mut revisions = std::collections::BTreeMap::new();
    for (id, path, text) in reports {
        std::fs::write(c.join(path), text).unwrap();
        entries.insert(
            (*id).to_owned(),
            investigation::parse_established(text.as_bytes(), id, path)
                .unwrap()
                .state,
        );
        revisions.insert(
            (*id).to_owned(),
            source_revision::fingerprint(Domain::Investigation, id, path, text),
        );
    }
    let index = index::build_index(
        IndexV4 {
            schema_version: 4,
            namespace: "investigations".into(),
            definition_version: 11,
            metadata: serde_json::json!({}),
            source_revision: Revision {
                metadata: source_revision::metadata_fingerprint(Domain::Investigation),
                entries: revisions,
            },
            entries,
        },
        &Definition,
    )
    .unwrap();
    std::fs::write(
        c.join("investigation-index.json"),
        index::serialize_index(&index, &Definition).unwrap(),
    )
    .unwrap();
}
#[test]
fn published_rename_updates_referrer_and_discard_rejects_references() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("investigations");
    std::fs::create_dir(&c).unwrap();
    let old = report("261106-old", false);
    let successor = report("261106-next", false).replace(
        "relations: []",
        "relations:\n  - type: \"复查\"\n    target: \"261106-old\"\n    summary: \"Reason\"",
    );
    publish_fixture(
        &c,
        &[
            ("261106-old", "old.md", old),
            ("261106-next", "next.md", successor),
        ],
    );
    let result = run(
        dir.path(),
        &mut op(Action::Discard {
            confirm_recorded: false,
            delete_owned_resources: false,
        }),
    );
    assert!(!result.committed);
    assert_eq!(result.errors[0].target.as_deref(), Some("261106-old"));
    assert!(
        result.errors[0]
            .reason
            .as_deref()
            .unwrap()
            .contains("261106-next")
    );
    assert!(c.join("old.md").exists());
    let result = run(
        dir.path(),
        &mut op(Action::Rename {
            target: "new".into(),
            confirm_recorded_report: false,
            confirm_recorded_candidate: false,
        }),
    );
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert!(result.committed);
    assert_eq!(
        result.value.as_ref().unwrap().impact.established_relations,
        1
    );
    assert_eq!(result.value.as_ref().unwrap().impact.candidate_relations, 0);
    assert!(
        std::fs::read_to_string(c.join("next.md"))
            .unwrap()
            .contains("target: \"261106-new\"")
    );
    assert!(c.join("new.md").exists());
    assert!(!c.join("old.md").exists());
}
#[test]
fn git_recorded_candidate_requires_explicit_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("investigations");
    std::fs::create_dir(&c).unwrap();
    commit_fixture(
        dir.path(),
        "investigation-identity/investigations/candidate.txt",
        "investigations/_candidate.old",
    );
    let invoke = |yaml: &str| {
        let request = dir.path().join("request.yaml");
        std::fs::write(&request, yaml).unwrap();
        std::process::Command::new(env!("CARGO_BIN_EXE_investigation-report"))
            .args(["batch", "--request-file"])
            .arg(&request)
            .args(["--apply", "--root"])
            .arg(dir.path())
            .args(["--investigations-dir", "investigations", "--json"])
            .output()
            .unwrap()
    };
    let original = std::fs::read(c.join("_candidate.old")).unwrap();
    let discard = invoke("operations: [{action: discard, selector: 261106-old}]");
    let failure: serde_json::Value = serde_json::from_slice(&discard.stdout).unwrap();
    assert_eq!(discard.status.code(), Some(1), "{failure}");
    assert_eq!(
        failure["result"]["operations"][0]["result"]["requiresRecordedDeletionConfirmation"],
        true
    );
    assert_eq!(
        failure["result"]["operations"][0]["result"]["committed"],
        false
    );
    assert_eq!(std::fs::read(c.join("_candidate.old")).unwrap(), original);
    let rename = "operations:\n  - action: rename\n    selector: 261106-old\n    to: new\n";
    for confirmation in ["", "    rename_recorded_report: true\n"] {
        let out = invoke(&format!("{rename}{confirmation}"));
        let envelope: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(out.status.code(), Some(1), "{envelope}");
        let row = &envelope["result"]["operations"][0];
        assert_eq!(row["result"]["committed"], false);
        let denial = &row["diagnostics"][0];
        assert_eq!(denial["target"], "261106-old");
        assert!(
            denial["recovery"]
                .as_str()
                .unwrap()
                .contains("rename_recorded_candidate: true")
        );
        assert_eq!(std::fs::read(c.join("_candidate.old")).unwrap(), original);
        assert!(!c.join("_candidate.new").exists());
    }
    let out = invoke(&format!("{rename}    rename_recorded_candidate: true\n"));
    let envelope: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{envelope}");
    assert_eq!(
        envelope["result"]["operations"][0]["result"]["committed"],
        true
    );
    assert!(!c.join("_candidate.old").exists());
    assert!(c.join("_candidate.new").exists());
}
#[test]
fn legacy_candidate_same_path_identity_update_commits() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("investigations");
    std::fs::create_dir(&c).unwrap();
    std::fs::write(c.join("_candidate.old"), report("old", false)).unwrap();
    let mut operation = op(Action::Rename {
        target: "261106-old".into(),
        confirm_recorded_report: false,
        confirm_recorded_candidate: false,
    });
    operation.selector = "old".into();
    let out = run(dir.path(), &mut operation);
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert!(out.committed);
    assert!(
        std::fs::read_to_string(c.join("_candidate.old"))
            .unwrap()
            .contains("id: \"261106-old\"")
    );
}
#[test]
fn malformed_head_index_never_becomes_empty_history() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("investigations");
    std::fs::create_dir(&c).unwrap();
    commit_fixture(
        dir.path(),
        "history-invalid/investigations/index.txt",
        "investigations/investigation-index.json",
    );
    std::fs::remove_file(c.join("investigation-index.json")).unwrap();
    std::fs::write(c.join("_candidate.old"), report("261106-old", false)).unwrap();
    let out = run(
        dir.path(),
        &mut op(Action::Discard {
            confirm_recorded: true,
            delete_owned_resources: true,
        }),
    );
    assert!(!out.committed);
    assert!(out.errors.iter().any(|e| e.code == "history-index"));
    assert!(c.join("_candidate.old").exists());
}

#[path = "investigation_identity/cli_resources.rs"]
mod cli_resources;

#[path = "investigation_identity/owner_scope_contracts.rs"]
mod owner_scope_contracts;
