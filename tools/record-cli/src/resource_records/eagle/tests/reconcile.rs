//! Batch outcomes based on authoritative Eagle readback, not local journals.

use super::*;

mod replacement_recovery;

const REGISTER: &str = "library_id: fixture
operations:
  - {action: register, ref: R@v1, source: unique-file-name.png, title: Original, tags: [original]}
  - {action: relation-add, id: e, from: R@v1, to: evidence, type: evidence, terminal: true}
";
const REGISTER_ONE: &str = "library_id: fixture
operations:
  - {action: register, ref: R@v1, source: unique-file-name.png, title: Original}
";

fn apply(f: &Fixture, adapter: &mut Eagle, yaml: &str) -> Value {
    let target = Target {
        library_id: "fixture".into(),
        library_path: f.probe.borrow().path.clone(),
    };
    let report = batch::apply(
        &Request::parse(yaml).unwrap(),
        &f.tmp.path().join("request.yaml"),
        &target,
        adapter,
    )
    .unwrap();
    serde_json::to_value(report).unwrap()
}

fn rejected_registration(f: &Fixture, yaml: &str) -> (PathBuf, Value) {
    use fixture::ReplaceFixture::{RejectMissingSource, SaveWithoutReceipt};
    f.source();
    let index =
        f.fixed(&json!({"schemaVersion":2,"libraryId":"fixture","idHighWater":0,"currentByLineage":{},"receipts":{},"cardPlans":{},"resources":[],"relations":[]}));
    f.probe.borrow_mut().replacement = Some(RejectMissingSource);
    let first = apply(f, &mut f.reopen_fixed(), yaml);
    assert_eq!(first["operations"][0]["status"], "unknown", "{first}");
    f.probe.borrow_mut().replacement = Some(SaveWithoutReceipt);
    (index, first)
}

#[test]
fn published_registration_with_lost_receipt_is_proved_by_id_without_scanning_annotations() {
    let f = Fixture::new();
    let source = f.source();
    f.fixed(&json!({"schemaVersion":2,"libraryId":"fixture","idHighWater":0,"currentByLineage":{},"receipts":{},"cardPlans":{},"resources":[],"relations":[]}));
    {
        let mut p = f.probe.borrow_mut();
        p.items.push(json!({
            "id":"UNRELATED",
            "tags":[OBJECT_TAG],
            "annotation":"malformed unrelated note"
        }));
        p.replacement = Some(fixture::ReplaceFixture::SaveWithoutReceipt);
    }
    let output = apply(&f, &mut f.reopen_fixed(), REGISTER);
    assert_eq!(output["status"], "applied", "{output}");
    assert_eq!(output["operations"][1]["status"], "applied");
    let read = f.reopen_fixed().current().unwrap();
    let published = read.record("R").unwrap();
    assert_eq!(published.tags, ["original"]);
    assert_eq!(read.edges.len(), 1);
    assert_eq!(read.edges[0].from, "R@v1");
    let original = published.versions[0].file.as_ref().unwrap();
    let evidence = &output["operations"][0]["evidence"]["object"];
    assert_eq!(evidence["itemId"], original.locator);
    assert_eq!(evidence["sha256"], source.sha256);
    let p = f.probe.borrow();
    let item = p
        .items
        .iter()
        .find(|item| item["id"] == original.locator)
        .unwrap();
    let key_tag = item["tags"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tag| tag.as_str().unwrap().starts_with("rr-registration-"))
        .unwrap();
    let object = json!([original.locator]);
    assert!(p.gets.iter().any(|args| args["ids"] == object));
    assert!(p.gets.iter().any(|args| args["tags"] == json!([key_tag])));
    for args in &p.gets {
        assert!(
            args["ids"] == object
                || args["ids"] == json!(["FIXED"])
                || args["tags"] == json!([key_tag]),
            "unscoped lookup: {args}"
        );
    }
    assert_eq!((p.adds, p.replacements), (1, 2));
}

#[test]
fn unknown_import_stops_only_its_batch_and_leaves_existing_journal_untouched() {
    let f = Fixture::writable_fixed(json!([]));
    f.source();
    let journal = f.tmp.path().join("old-recovery.jsonl");
    fs::write(&journal, "old batch evidence").unwrap();
    f.probe.borrow_mut().fail_add_receipt = true;
    let stopped = apply(&f, &mut f.reopen_fixed(), REGISTER);
    assert_eq!(stopped["operations"][0]["status"], "unknown", "{stopped}");
    assert_eq!(stopped["operations"][1]["status"], "not-executed");
    assert_eq!(
        stopped["operations"][0]["evidence"]["unpublishedObjectIds"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(f.reopen_fixed().current().unwrap().record("R").is_err());

    f.probe.borrow_mut().fail_add_receipt = false;
    let unrelated = "library_id: fixture
operations:
  - {action: register, ref: S@v1, source: unique-file-name.png, title: Original}
";
    let read = apply(&f, &mut f.reopen_fixed(), unrelated);
    assert_eq!(read["status"], "applied", "{read}");
    let current = f.reopen_fixed().current().unwrap();
    assert!(current.record("S").is_ok());
    assert!(current.record("R").is_err());
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (2, 1));
    assert_eq!(
        p.items
            .iter()
            .filter(|item| item["tags"]
                .as_array()
                .unwrap()
                .contains(&json!(OBJECT_TAG)))
            .count(),
        2
    );
    assert_eq!(fs::read_to_string(journal).unwrap(), "old batch evidence");
}

#[test]
fn a_published_object_with_a_rejected_index_is_not_imported_twice() {
    let f = Fixture::new();
    let (_, first) = rejected_registration(&f, REGISTER_ONE);
    assert!(f.reopen_fixed().current().unwrap().record("R").is_err());

    let imported = first["operations"][0]["evidence"]["unpublishedObjectIds"][0]
        .as_str()
        .unwrap();
    // Model the pre-change import: no input filename in the note, but the
    // verified original still has its original name and nobody edited the
    // imported display. A separate case covers the conflicting manual name.
    {
        let mut p = f.probe.borrow_mut();
        let item = p
            .items
            .iter_mut()
            .find(|item| item["id"] == imported)
            .unwrap();
        let mut note: Value = serde_json::from_str(item["annotation"].as_str().unwrap()).unwrap();
        note.as_object_mut().unwrap().remove("filename");
        let old = PathBuf::from(item["filePath"].as_str().unwrap());
        let original = old.with_file_name("unique-file-name.png");
        fs::rename(&old, &original).unwrap();
        item["annotation"] = json!(note.to_string());
        item["filePath"] = json!(original);
        item["thumbnailPath"] = json!(original);
        assert_eq!(item["name"], "unique-file-name");
    }
    let again = apply(&f, &mut f.reopen_fixed(), REGISTER_ONE);
    assert_eq!(again["operations"][0]["status"], "applied", "{again}");
    assert_eq!(
        again["operations"][0]["evidence"]["object"]["itemId"],
        imported
    );
    let reader = f.reopen_fixed();
    let snapshot = reader.current().unwrap();
    let original = snapshot.record("R").unwrap().versions[0]
        .file
        .as_ref()
        .unwrap();
    assert_eq!(original.locator, imported);
    assert_eq!(original.filename.as_deref(), Some("unique-file-name.png"));
    let source = fs::read(f.tmp.path().join("unique-file-name.png")).unwrap();
    assert_eq!(original.sha256, sha(&source));
    let mut bytes = Vec::new();
    reader
        .open_object(&snapshot, original)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    assert_eq!(bytes, source);
    assert_eq!(f.probe.borrow().adds, 1);
    assert_eq!(f.probe.borrow().replacements, 2);

    let replay = apply(&f, &mut f.reopen_fixed(), REGISTER_ONE);
    assert_eq!(replay["status"], "applied", "{replay}");
    assert_eq!(f.probe.borrow().adds, 1);
    assert_eq!(f.probe.borrow().replacements, 2);
}

#[test]
fn orphan_with_manually_renamed_card_is_not_republished_or_reimported() {
    let f = Fixture::new();
    let (index, first) = rejected_registration(&f, REGISTER_ONE);
    let id = first["operations"][0]["evidence"]["unpublishedObjectIds"][0]
        .as_str()
        .unwrap();
    let old = fs::read(&index).unwrap();
    let annotation = {
        let mut p = f.probe.borrow_mut();
        let card = p.items.iter_mut().find(|i| i["id"] == id).unwrap();
        card["name"] = json!("unrelated display title");
        card["annotation"].clone()
    };
    let stopped = apply(&f, &mut f.reopen_fixed(), REGISTER_ONE);
    assert_eq!(
        stopped["operations"][0]["status"], "not-applied",
        "{stopped}"
    );
    assert!(
        stopped["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("DISPLAY_CONFLICT")
    );
    assert_eq!(fs::read(index).unwrap(), old);
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (1, 1));
    let card = p.items.iter().find(|i| i["id"] == id).unwrap();
    assert_eq!(card["name"], "unrelated display title");
    assert_eq!(card["annotation"], annotation);
}

#[test]
fn ambiguous_or_unverified_prior_import_never_falls_back_to_add() {
    for (field, expected) in [
        ("duplicates", "multiple items"),
        ("libraryId", "WRONG_LIBRARY"),
        ("ref", "OBJECT_CONFLICT"),
        ("key", "OBJECT_CONFLICT"),
        ("tags", "OBJECT_CONFLICT"),
        ("bytes", "FINGERPRINT_MISMATCH"),
        ("filename", "ORIGINAL_NAME_MISMATCH"),
        ("legacy-filename", "ORIGINAL_NAME_MISMATCH"),
    ] {
        let f = Fixture::new();
        let (index, _) = rejected_registration(&f, REGISTER);
        let before = fs::read(&index).unwrap();
        let request = if field == "filename" {
            fs::copy(
                f.tmp.path().join("unique-file-name.png"),
                f.tmp.path().join("renamed.png"),
            )
            .unwrap();
            REGISTER.replace("unique-file-name.png", "renamed.png")
        } else {
            corrupt_prior_import(&f, field);
            REGISTER.to_owned()
        };
        let stopped = apply(&f, &mut f.reopen_fixed(), &request);
        assert_eq!(
            stopped["operations"][0]["status"], "not-applied",
            "{stopped}"
        );
        assert!(
            stopped["operations"][0]["reason"]
                .as_str()
                .unwrap()
                .contains(expected),
            "{field}: {stopped}"
        );
        let p = f.probe.borrow();
        assert_eq!((p.adds, p.replacements), (1, 1), "{field}");
        assert_eq!(fs::read(index).unwrap(), before, "{field}");
    }
}

fn corrupt_prior_import(f: &Fixture, field: &str) {
    let mut p = f.probe.borrow_mut();
    let item = p
        .items
        .iter_mut()
        .find(|item| item["id"] == "CREATED-1")
        .unwrap();
    match field {
        "duplicates" => {
            let mut duplicate = item.clone();
            duplicate["id"] = json!("DUPLICATE");
            p.items.push(duplicate);
        }
        "tags" => item["tags"]
            .as_array_mut()
            .unwrap()
            .retain(|tag| tag != "original"),
        "bytes" => fs::write(item["filePath"].as_str().unwrap(), b"wrong bytes").unwrap(),
        field => {
            let mut note: Value =
                serde_json::from_str(item["annotation"].as_str().unwrap()).unwrap();
            match field {
                "legacy-filename" => {
                    note.as_object_mut().unwrap().remove("filename");
                    item["name"] = json!("unique-file-name");
                }
                "ref" => note[field] = json!("Other@v1"),
                _ => note[field] = json!("wrong-value"),
            }
            item["annotation"] = json!(note.to_string());
        }
    }
}

#[test]
fn registration_commit_does_not_rebind_to_a_different_item_after_prepare() {
    let f = Fixture::new();
    let (index, _) = rejected_registration(&f, REGISTER_ONE);
    let before = fs::read(&index).unwrap();
    let mut writer = f.reopen_fixed();
    let op = serde_json::from_value(json!({
        "action":"register","ref":"R@v1","source":"unique-file-name.png","metadata":{"title":"Original"}
    }))
    .unwrap();
    let plan = writer.prepare(&op, Some(&f.source())).unwrap();
    {
        let mut p = f.probe.borrow_mut();
        let item = p
            .items
            .iter_mut()
            .find(|item| item["id"] == "CREATED-1")
            .unwrap();
        item["id"] = json!("OTHER-ID");
    }
    let receipt = writer.commit(&op, &plan);
    assert!(receipt.unwrap_err().to_string().contains("STALE_PLAN"));
    let p = f.probe.borrow();
    assert_eq!((p.adds, p.replacements), (1, 1));
    assert_eq!(fs::read(index).unwrap(), before);
}

#[test]
fn relation_edits_preserve_explicit_main_separately_from_whole_version() {
    let f = Fixture::writable_fixed(json!([]));
    let mut writer = f.reopen_fixed();
    let register = registration();
    let source = f.source();
    let plan = writer.prepare(&register, Some(&source)).unwrap();
    writer.commit(&register, &plan).unwrap();
    let other: Operation = serde_json::from_value(json!({
        "action":"register","ref":"S@v1","source":"unique-file-name.png","metadata":{"title":"Original"}
    }))
    .unwrap();
    let plan = writer.prepare(&other, Some(&source)).unwrap();
    writer.commit(&other, &plan).unwrap();
    let add: Operation = serde_json::from_value(json!({
        "action":"relation-add","id":"main-reference","from":"R@v1/main",
        "to":"S@v1","type":"reference"
    }))
    .unwrap();
    let plan = writer.prepare(&add, None).unwrap();
    writer.commit(&add, &plan).unwrap();
    let read = f.reopen_fixed().current().unwrap();
    assert_eq!(read.edges[0].from, "R@v1/main");
    assert_eq!(read.edges[0].to.as_deref(), Some("S@v1"));
    let plan = writer.prepare(&add, None).unwrap();
    writer.commit(&add, &plan).unwrap();
    assert_eq!(
        f.reopen_fixed().current().unwrap().revision,
        read.revision,
        "same exact endpoints are idempotent"
    );
    let update: Operation = serde_json::from_value(json!({
        "action":"relation-update","id":"main-reference","to":"S@v1/main"
    }))
    .unwrap();
    let plan = writer.prepare(&update, None).unwrap();
    writer.commit(&update, &plan).unwrap();
    let read = f.reopen_fixed().current().unwrap();
    assert_eq!(read.edges[0].to.as_deref(), Some("S@v1/main"));
}
