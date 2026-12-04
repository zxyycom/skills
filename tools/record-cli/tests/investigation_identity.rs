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
    git(&["add", "--", target]);
    git(&[
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "-c",
        "maintenance.auto=false",
        "-c",
        "core.hooksPath=.git/fixture-hooks",
        "-c",
        "commit.gpgSign=false",
        "commit",
        "-qm",
        "fixture",
    ]);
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

#[cfg(unix)]
#[path = "investigation_identity/owner_scope_contracts.rs"]
mod owner_scope_contracts;
