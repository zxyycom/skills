use super::*;

#[test]
fn split_requires_complete_successor_graph_and_fails_without_writes() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("decisions");
    std::fs::create_dir(&c).unwrap();
    std::fs::write(c.join("old.md"), candidate("261105-old", "[]")).unwrap();
    let root = open_root(dir.path()).unwrap();
    assert_eq!(
        run_transaction(&root, &mut operation("old")).status,
        TxStatus::Ok
    );
    let relations = "\n  - type: 拆分\n    target: 261105-old\n    summary: A reason";
    std::fs::write(c.join("first.md"), candidate("261106-first", relations)).unwrap();
    std::fs::write(c.join("second.md"), candidate("261106-second", relations)).unwrap();
    let before = std::fs::read(c.join("decision-index.json")).unwrap();
    let mut op = operation("first");
    assert!(preflight(&root, &mut op).is_err());
    assert_eq!(
        std::fs::read(c.join("decision-index.json")).unwrap(),
        before
    );
    assert!(c.join("old.md").exists());
    op.publish_only = false;
    op.successors.push(Successor {
        selector: "second".into(),
        alignment: Alignment::Aligned,
    });
    let preview = preflight(&root, &mut op).unwrap();
    assert_eq!(preview.value.review.len(), 2);
    let result = run_transaction(&root, &mut op);
    assert_eq!(result.status, TxStatus::Ok, "{:?}", result.errors);
    assert!(result.committed);
    assert!(c.join("archive/old.md").exists());
    let index = std::fs::read(c.join("decision-index.json")).unwrap();
    let parsed =
        record_cli::index::parse_index(&index, &record_cli::domains::decision::Definition).unwrap();
    assert_eq!(parsed.index().entries["261105-old"].status, "archived");
    for (id, alignment) in [("261106-first", "unaligned"), ("261106-second", "aligned")] {
        let state = &parsed.index().entries[id];
        assert_eq!(state.status, "active");
        assert_eq!(state.alignment, alignment);
        assert_eq!(state.relations.len(), 1);
        assert_eq!(state.relations[0].relation_type, "拆分");
        assert_eq!(state.relations[0].target, "261105-old");
        assert!(
            preview
                .value
                .review
                .iter()
                .any(|review| review.source_id == id)
        );
    }
}

#[cfg(unix)]
#[test]
fn cli_publish_write_failure_preserves_existing_source() {
    use std::os::unix::process::CommandExt;
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("decisions");
    std::fs::create_dir(&c).unwrap();
    let original = candidate("261106-one", "[]");
    let source = c.join("one.md");
    std::fs::write(&source, &original).unwrap();
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_decision-records"));
    command
        .args([
            "publish",
            "261106-one",
            "--alignment",
            "unaligned",
            "--root",
        ])
        .arg(dir.path())
        .args(["--decisions-dir", "decisions", "--json"]);
    // Fail the first file write while leaving JSON output usable.
    unsafe {
        command.pre_exec(|| {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            let limit = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::setrlimit(libc::RLIMIT_FSIZE, &limit) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let output = command.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["ok"], false);
    assert!(json["error"]["code"].is_string());
    assert_eq!(json["result"]["committed"], false);
    assert!(!json["diagnostics"].as_array().unwrap().is_empty());
    assert_eq!(std::fs::read_to_string(source).unwrap(), original);
    assert!(!c.join("decision-index.json").exists());
}

#[test]
fn evolution_discards_established_only_when_final_successor_graph_is_valid() {
    use record_cli::mutations::contract::DecisionRelationOverride;
    let dir = tempfile::tempdir().unwrap();
    let collection = dir.path().join("decisions");
    std::fs::create_dir(&collection).unwrap();
    std::fs::write(collection.join("old.md"), candidate("261105-old", "[]")).unwrap();
    let root = open_root(dir.path()).unwrap();
    assert_eq!(
        run_transaction(&root, &mut operation("old")).status,
        TxStatus::Ok
    );
    std::fs::write(
        collection.join("next.md"),
        candidate("261106-next", "\n  - type: 修订\n    target: 261105-old"),
    )
    .unwrap();
    let before_index = std::fs::read(collection.join("decision-index.json")).unwrap();
    let before_old = std::fs::read(collection.join("old.md")).unwrap();
    let before_next = std::fs::read(collection.join("next.md")).unwrap();
    let mut op = operation("next");
    op.publish_only = false;
    op.discard = Some("old".into());
    assert!(preflight(&root, &mut op).is_err());
    assert_eq!(
        std::fs::read(collection.join("decision-index.json")).unwrap(),
        before_index
    );
    assert_eq!(
        std::fs::read(collection.join("old.md")).unwrap(),
        before_old
    );
    assert_eq!(
        std::fs::read(collection.join("next.md")).unwrap(),
        before_next
    );
    op.relations = DecisionRelationOverride::All(vec![]);
    let result = run_transaction(&root, &mut op);
    assert_eq!(result.status, TxStatus::Ok, "{:?}", result.errors);
    assert!(result.committed);
    let index = std::fs::read(collection.join("decision-index.json")).unwrap();
    let parsed =
        record_cli::index::parse_index(&index, &record_cli::domains::decision::Definition).unwrap();
    assert!(!parsed.index().entries.contains_key("261105-old"));
    assert!(parsed.index().entries["261106-next"].relations.is_empty());
    assert!(!collection.join("old.md").exists());
    assert!(
        std::fs::read_to_string(collection.join("next.md"))
            .unwrap()
            .contains("status: active")
    );
}
