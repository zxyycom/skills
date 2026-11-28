use super::*;
use serde_json::{Value, json, to_value};
use std::{fs, io::Write};
mod confirmation;
mod fixture;
mod registration;
use fixture::{Adapter, Fixture};

const TWO: &str = "library_id: demo\noperations:\n  - {action: relation-remove, id: one}\n  - {action: relation-remove, id: two}\n";
const THREE: &str = "library_id: demo\noperations:\n  - {action: relation-remove, id: one}\n  - {action: relation-remove, id: two}\n  - {action: relation-remove, id: three}\n";

#[test]
fn static_preview_accepts_change_example_and_hashes_registration_without_a_library() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("request.yaml");
    let example = "library_id: example-library\noperations:\n  - {action: metadata-update, id: IMG-RESULT, expected: {tags: [候选]}, set: {tags: [留用]}}\n  - {action: relation-add, id: result-base-input, type: input, from: IMG-RESULT@v1, to: IMG-BASE@v1, role: 底图, order: 1}\n";
    let example = to_value(Request::parse(example).unwrap().preview(&file).unwrap()).unwrap();
    assert_eq!(example["operations"][1]["action"], "relation-add");
    fs::create_dir(dir.path().join("input")).unwrap();
    fs::write(dir.path().join("input/source.bin"), b"synthetic").unwrap();
    let register = Request::parse("library_id: demo\npath_root: input\noperations:\n  - {action: register, ref: A@v1, source: source.bin}\n").unwrap();
    let output = to_value(register.preview(&file).unwrap()).unwrap();
    assert_eq!(output["status"], "static-passed");
    assert_eq!(
        output["operations"][0]["sha256"],
        "b3cc0475bb78a5026098858e9889acf666d31062d513d303314eca31d36e72f2"
    );
    assert!(
        output["operations"][0]["unchecked"]
            .as_array()
            .unwrap()
            .contains(&json!("library identity"))
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn static_validation_rejects_invalid_contract_before_opening_sources() {
    for (ops, reason) in [
        (
            "- {action: register, ref: A@v1, source: absent, surprise: 1}",
            "unknown field",
        ),
        (
            "- {action: register, ref: A@v1, source: absent, tags: null}",
            "invalid type",
        ),
        (
            "- {action: relation-remove, id: x, 'id': y}",
            "duplicate YAML key",
        ),
        ("- {action: relation-remove, id: !!str x}", "explicit tags"),
        (
            "- {action: relation-remove, id: &x id}\n- {action: relation-remove, id: *x}",
            "aliases",
        ),
        (
            "- {action: relation-update, id: x, to: A@v1}\n- {action: register, ref: A@v1, source: absent}",
            "forward reference",
        ),
        (
            "- {action: metadata-update, id: A, expected: {tags: [x]}, set: {tags: [y]}}\n- {action: register, ref: A@v1, source: absent}",
            "forward reference",
        ),
        (
            "- {action: pack-create, ref: P@v1, members: [{id: x, target: A@v1}]}\n- {action: pack-create, ref: Q@v1, members: [{id: x, target: P@v1}]}",
            "nested pack",
        ),
        (
            "- {action: pack-create, ref: P@v1, members: [{id: x, target: A@v1}]}\n- {action: relation-add, id: e, from: P@v1#wrong, to: B@v1, type: reference}",
            "unknown pack member",
        ),
        (
            "- {action: metadata-update, id: A, expected: {tags: [x]}, set: {tags: [y]}}\n- {action: metadata-update, id: A, expected: {tags: [x]}, set: {tags: [z]}}",
            "conflicting metadata",
        ),
        (
            "- {action: relation-add, id: one, from: A@v1, to: B@v1, type: input, role: base, order: 1}\n- {action: relation-add, id: two, from: A@v1, to: C@v1, type: input, role: other, order: 1}",
            "conflicting input order",
        ),
        (
            "- {action: register, ref: A@v1#main, source: absent}",
            "canonical reference",
        ),
    ] {
        let input = format!(
            "library_id: demo\noperations:\n  {}\n",
            ops.replace('\n', "\n  ")
        );
        let error = Request::parse(&input).unwrap_err();
        assert!(error.contains(reason), "{input}\n{error}");
    }
}

#[test]
fn title_request_keeps_registration_filename_independent_and_requires_nonempty_titles() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("edit-title.yaml");
    let filename = "title-probe-original-name.txt";
    fs::write(dir.path().join(filename), "synthetic").unwrap();
    let example = "library_id: example-library\noperations:\n  - {action: register, ref: TITLE-PROBE@v1, source: title-probe-original-name.txt, title: 黄昏侧影}\n  - {action: metadata-update, id: TITLE-PROBE, expected: {title: 黄昏侧影}, set: {title: 远海逆光}}\n";
    let request = Request::parse(example).unwrap();
    assert!(matches!(request.operations(), [
        Operation::Register { source, metadata, .. },
        Operation::MetadataUpdate { expected, set, .. },
    ] if source == filename
        && metadata.title.as_deref() == Some("黄昏侧影")
        && expected.title.as_deref() == Some("黄昏侧影")
        && set.title.as_deref() == Some("远海逆光")));
    assert_eq!(
        to_value(request.preview(&path).unwrap()).unwrap()["status"],
        "static-passed"
    );
    for (old, new) in [
        ("title: 黄昏侧影", "title: '  '"),
        ("set: {title: 远海逆光}", "set: {title: 10}"),
        ("expected: {title: 黄昏侧影}", "expected: {}"),
    ] {
        assert!(Request::parse(&example.replacen(old, new, 1)).is_err());
    }
}

#[test]
fn unfinished_journal_preserves_stopped_observation_when_offline() {
    for loses_receipt in [false, true] {
        let fixture = Fixture::new();
        let mut writer = Adapter {
            lose_receipt: loses_receipt.then_some("one"),
            fail_readback: Some("one"),
            observed_partial_object: Some("object-17"),
            ..Default::default()
        };
        let stopped = fixture.apply(TWO, &mut writer);
        assert_eq!(
            statuses(&stopped),
            [ItemStatus::Unknown, ItemStatus::NotExecuted]
        );
        let journal = stopped.journal.as_ref().unwrap();
        let durable = fs::read(journal).unwrap();
        assert!(std::str::from_utf8(&durable).unwrap().contains("object-17"));
        let mut offline = Adapter {
            fail_readback: Some("one"),
            ..Default::default()
        };
        let report = to_value(fixture.apply(TWO, &mut offline)).unwrap();
        let reconciliation = &report["reconciliation"][0];
        let historical = &reconciliation["observedAtStop"];
        assert_eq!(historical["observation"]["status"], "unknown");
        assert_eq!(
            historical["observation"]["reason"],
            "object seen; index unavailable"
        );
        assert_eq!(
            historical["observation"]["evidence"]["unpublishedObjectIds"],
            json!(["object-17"])
        );
        let reason = historical["reason"].as_str().unwrap();
        assert!(reason.contains(if loses_receipt {
            "lost commit receipt"
        } else {
            "readback did not prove application"
        }));
        assert_eq!(
            reconciliation["operations"][0]["reason"],
            "readback unavailable"
        );
        assert!(offline.prepared.is_empty() && offline.committed.is_empty());
        assert_eq!(fs::read(journal).unwrap(), durable);
    }
}

fn statuses(report: &Report) -> Vec<ItemStatus> {
    report
        .operations
        .iter()
        .map(|i| i.observation.status)
        .collect()
}

#[test]
fn unsupported_later_operation_blocks_every_write_and_leaves_no_journal() {
    let fixture = Fixture::new();
    let mut adapter = Adapter {
        reject: Some("two"),
        ..Default::default()
    };
    let result = fixture.apply(THREE, &mut adapter);
    assert_eq!(
        statuses(&result),
        [
            ItemStatus::NotExecuted,
            ItemStatus::NotApplied,
            ItemStatus::NotExecuted
        ]
    );
    assert_eq!(adapter.capabilities.into_inner(), ["one", "two", "three"]);
    assert!(adapter.prepared.is_empty() && adapter.committed.is_empty());
    assert_eq!(
        fs::read_dir(&fixture.target.recovery_dir).unwrap().count(),
        0
    );
}

#[test]
fn precondition_failure_preserves_verified_earlier_result_and_stops_later_items() {
    let fixture = Fixture::new();
    let mut adapter = Adapter {
        fail_prepare: Some("two"),
        ..Default::default()
    };
    let result = fixture.apply(THREE, &mut adapter);
    assert!(!result.is_applied());
    assert_eq!(
        statuses(&result),
        [
            ItemStatus::Applied,
            ItemStatus::NotApplied,
            ItemStatus::NotExecuted
        ]
    );
    assert_eq!(adapter.prepared, ["one", "two"]);
    assert_eq!(adapter.committed, ["one"]);
    assert_eq!(adapter.observed, ["one"]);
}

#[test]
fn lost_receipt_stops_and_restart_does_not_reopen_or_reimport_source() {
    let fixture = Fixture::new();
    let source = fixture.request_file.with_file_name("original.bin");
    fs::write(&source, b"original").unwrap();
    let request = "library_id: demo\noperations:\n  - {action: register, ref: A@v1, source: original.bin}\n  - {action: relation-remove, id: two}\n";
    let mut adapter = Adapter {
        lose_receipt: Some("A@v1"),
        ..Default::default()
    };
    let stopped = fixture.apply(request, &mut adapter);
    assert_eq!(
        statuses(&stopped),
        [ItemStatus::Unknown, ItemStatus::NotExecuted]
    );
    let journal = stopped.journal.unwrap();
    let bytes = fs::read(&journal).unwrap();
    let original_path = source.canonicalize().unwrap();
    fs::remove_file(source).unwrap();

    let mut restarted = Adapter::default();
    let output = to_value(fixture.apply(request, &mut restarted)).unwrap();
    let origin = &output["reconciliation"][0]["origin"];
    assert_eq!(origin["path"], to_value(original_path).unwrap());
    assert_eq!(origin["sha256"], adapter.staged_source.unwrap().sha256);
    assert!(origin["identity"]["file"].is_u64() && origin["identity"]["volume"].is_u64());
    assert_eq!(
        output["reconciliation"][0]["operations"][0]["status"],
        "unknown"
    );
    assert_eq!(
        output["reconciliation"][0]["operations"][0]["reason"],
        "target observed without a durable commit receipt"
    );
    assert_eq!(restarted.observed, ["A@v1"]);
    assert!(restarted.prepared.is_empty() && restarted.committed.is_empty());
    assert_eq!(fs::read(journal).unwrap(), bytes);
}

#[test]
fn restart_with_durable_receipt_reports_readback_without_continuing_batch() {
    let fixture = Fixture::new();
    let mut writer = Adapter {
        fail_readback: Some("two"),
        ..Default::default()
    };
    let stopped = fixture.apply(THREE, &mut writer);
    assert_eq!(
        statuses(&stopped),
        [
            ItemStatus::Applied,
            ItemStatus::Unknown,
            ItemStatus::NotExecuted
        ]
    );
    let mut reader = Adapter::default();
    let result = to_value(fixture.apply(TWO, &mut reader)).unwrap();
    let prior = &result["reconciliation"][0]["operations"];
    assert_eq!(prior[0]["status"], "applied");
    assert_eq!(prior[1]["status"], "applied");
    assert_eq!(prior[2]["status"], "not-executed");
    assert_eq!(reader.observed, ["two"]);
    assert!(reader.prepared.is_empty() && reader.committed.is_empty());
}

#[test]
fn damaged_journal_cannot_prove_later_operations_were_not_executed() {
    let fixture = Fixture::new();
    let mut writer = Adapter {
        lose_receipt: Some("two"),
        ..Default::default()
    };
    let stopped = fixture.apply(THREE, &mut writer);
    let path = stopped.journal.unwrap();
    let mut file = fs::OpenOptions::new().append(true).open(path).unwrap();
    file.write_all(b"bad event\n{\"later\":true}\n").unwrap();
    drop(file);
    let mut reader = Adapter::default();
    let result = to_value(fixture.apply(TWO, &mut reader)).unwrap();
    assert_eq!(
        result["reconciliation"][0]["operations"][0]["status"],
        "applied"
    );
    assert_eq!(
        result["reconciliation"][0]["operations"][2]["status"],
        "unknown"
    );
    assert!(reader.observed.is_empty() && reader.committed.is_empty());
}
