//! The fixture implements only Eagle's observed public requests and receipts.
//! It never connects to the running plugin or mutates a real library.

use super::*;
use crate::resource_records::{
    batch::{self, ItemStatus, Operation, Request, Source, Target, WriteAdapter},
    cli::show_probe,
    projection::{MemberTarget, ReadAdapter},
};
mod current;
mod fixture;
mod query;
mod reconcile;
use fixture::Fixture;

fn registration() -> Operation {
    serde_json::from_value(json!({"action":"register","ref":"R@v1","source":"unique-file-name.png","metadata":{"tags":["source-tag"]}})).unwrap()
}

fn metadata(from: &str, to: &str) -> Operation {
    serde_json::from_value(
        json!({"action":"metadata-update","id":"R","expected":{"tags":[from]},"set":{"tags":[to]}}),
    )
    .unwrap()
}

#[test]
fn import_receipt_loss_does_not_reimport_unpublished_object() {
    let f = Fixture::new();
    let mut eagle = f.reopen();
    eagle.initialize_current_index(true).unwrap();
    let op = registration();
    let plan = eagle.prepare(&op, Some(&f.source())).unwrap();
    f.probe.borrow_mut().fail_add_receipt = true;
    assert!(
        eagle
            .commit(&op, &plan)
            .unwrap_err()
            .contains("WRITE_OUTCOME_UNKNOWN")
    );
    let mut next = f.reopen();
    assert!(next.current().unwrap().records.is_empty());
    let observed = next.read_back(&op, &plan);
    assert_eq!(observed.status, ItemStatus::Unknown);
    assert_eq!(
        observed.evidence.unwrap()["unpublishedObjectIds"],
        json!(["CREATED-2"])
    );
    assert!(
        next.prepare(&op, Some(&f.source()))
            .unwrap_err()
            .contains("ORPHAN_OR_REF_CONFLICT")
    );
    assert_eq!(f.probe.borrow().adds, 2);
}

#[test]
fn index_publication_failure_keeps_old_head_and_blocks_another_candidate() {
    let f = Fixture::new();
    let mut eagle = f.reopen();
    eagle.initialize_current_index(true).unwrap();
    let register = registration();
    let plan = eagle.prepare(&register, Some(&f.source())).unwrap();
    eagle.commit(&register, &plan).unwrap();
    let before = f.reopen().current().unwrap().revision;
    let op = metadata("source-tag", "new-tag");
    let plan = eagle.prepare(&op, None).unwrap();
    f.probe.borrow_mut().lose_update_before_save = true;
    assert!(
        eagle
            .commit(&op, &plan)
            .unwrap_err()
            .contains("WRITE_OUTCOME_UNKNOWN")
    );
    let mut next = f.reopen();
    assert_eq!(next.current().unwrap().revision, before);
    let receipt = next.read_back(&op, &plan);
    assert_eq!(receipt.status, ItemStatus::Unknown);
    assert_eq!(
        receipt.evidence.unwrap()["unpublishedIndex"]["parent"],
        before
    );
    let adds = f.probe.borrow().adds;
    assert!(
        next.prepare(&op, None)
            .unwrap_err()
            .contains("PENDING_PUBLICATION")
    );
    assert_eq!(f.probe.borrow().adds, adds);
}

#[test]
fn metadata_and_relation_edits_are_visible_on_new_adapter_without_touching_original() {
    let f = Fixture::new();
    let mut eagle = f.reopen();
    eagle.initialize_current_index(true).unwrap();
    let op = registration();
    let plan = eagle.prepare(&op, Some(&f.source())).unwrap();
    eagle.commit(&op, &plan).unwrap();
    let operations = [
        metadata("source-tag", "indexed-tag"),
        serde_json::from_value(json!({
            "action":"relation-add","id":"e","from":"R@v1#main","to":"evidence-path",
            "type":"input","order":1,"role":"base","terminal":true
        }))
        .unwrap(),
        serde_json::from_value(json!({"action":"relation-update","id":"e","role":"mask"})).unwrap(),
        serde_json::from_value(json!({"action":"relation-remove","id":"e"})).unwrap(),
    ];
    for (i, op) in operations.iter().enumerate() {
        let plan = eagle.prepare(op, None).unwrap();
        eagle.commit(op, &plan).unwrap();
        let mut next = f.reopen();
        let observed = next.current().unwrap();
        assert_eq!(observed.records[0].tags, ["indexed-tag"]);
        assert_eq!(observed.edges.len(), usize::from(i == 1 || i == 2));
        if let Some(edge) = observed.edges.first() {
            assert_eq!(edge.from, "R@v1");
            assert_eq!(edge.terminal, Some(json!({"target":"evidence-path"})));
            assert_eq!(
                edge.role.as_deref(),
                Some(if i == 1 { "base" } else { "mask" })
            );
        }
        assert_eq!(next.read_back(op, &plan).status, ItemStatus::Applied);
    }
    let p = f.probe.borrow();
    assert_eq!(
        p.items[1]["tags"],
        json!(["source-tag", "resource-next-object-v1"])
    );
    assert_eq!(
        fs::read(p.items[1]["filePath"].as_str().unwrap()).unwrap(),
        b"exact source bytes"
    );
}

#[test]
fn yaml_title_and_original_filename_remain_independent_across_title_edit() {
    let f = Fixture::new();
    f.source();
    let mut eagle = f.reopen();
    eagle.initialize_current_index(true).unwrap();
    let target = Target {
        adapter: "eagle".into(),
        library_id: "fixture".into(),
        library_path: f.probe.borrow().path.clone(),
        recovery_dir: f.tmp.path().join("recovery"),
    };
    fs::create_dir(&target.recovery_dir).unwrap();
    let request_path = f.tmp.path().join("request.yaml");
    let apply = |eagle: &mut Eagle, yaml: &str| {
        fs::write(&request_path, yaml).unwrap();
        let request = Request::parse(yaml).unwrap();
        let report = batch::apply(&request, &request_path, &target, eagle).unwrap();
        assert!(
            report.is_applied(),
            "{}",
            serde_json::to_string(&report).unwrap()
        );
    };
    apply(
        &mut eagle,
        "library_id: fixture\noperations:\n  - action: register\n    ref: R@v1\n    source: unique-file-name.png\n    title: skyline-title-probe\n",
    );
    let mut next = f.reopen();
    let before = next.current().unwrap();
    let rec = &before.records[0];
    assert_eq!(rec.title.as_deref(), Some("skyline-title-probe"));
    assert_eq!(
        rec.versions[0].file.as_ref().unwrap().filename.as_deref(),
        Some("unique-file-name.png")
    );
    let hits = |probe: &str| show_probe(&f.reopen(), probe).unwrap();
    assert_eq!(
        hits("skyline-title-probe")["hits"][0]["fields"],
        json!(["title"])
    );
    assert_eq!(
        hits("unique-file-name")["hits"][0]["fields"],
        json!(["filename"])
    );
    apply(
        &mut next,
        "library_id: fixture\noperations:\n  - action: metadata-update\n    id: R\n    expected:\n      title: skyline-title-probe\n    set:\n      title: changed-title-probe\n",
    );
    let after = f.reopen().current().unwrap();
    assert_eq!(
        after.records[0].title.as_deref(),
        Some("changed-title-probe")
    );
    let old = rec.versions[0].file.as_ref().unwrap();
    let new = after.records[0].versions[0].file.as_ref().unwrap();
    assert_eq!(
        (&new.filename, &new.locator, &new.sha256),
        (&old.filename, &old.locator, &old.sha256)
    );
    assert_eq!(hits("skyline-title-probe")["total"], 0);
    assert_eq!(
        hits("changed-title-probe")["hits"][0]["fields"],
        json!(["title"])
    );
    assert_eq!(
        hits("unique-file-name")["hits"][0]["fields"],
        json!(["filename"])
    );
}
