//! Isolated Web API state and checked original. No plugin or HTTP server is started.
use super::*;
use crate::resource_records::eagle::service::{CardIdentity, CardView};

mod name;

struct Card {
    f: Fixture,
    index: PathBuf,
    identity: CardIdentity,
    original: PathBuf,
}

impl Card {
    fn new() -> Self {
        let f = Fixture::writable_fixed(json!([]));
        let library = f.probe.borrow().path.clone();
        let original = library.join("42.media");
        let index = library.join("index.json");
        fs::write(&original, b"unchanged image").unwrap();
        let identity = CardIdentity {
            item_id: "CARD".into(),
            origin_ref: "42@v1".into(),
            key: "fixture-key".into(),
            sha256: sha(b"unchanged image"),
            filename: Some("42.png".into()),
        };
        let note = json!({"format":OBJECT_TAG,"libraryId":"fixture","ref":"42@v1","key":"fixture-key",
            "filename":"42.png","sha256":identity.sha256,"requestHash":"e".repeat(64)});
        let item = json!({"id":"CARD","name":"42","isDeleted":false,"annotation":note.to_string(),
            "tags":[OBJECT_TAG,format!("rr-registration-{}",sha(b"fixture-key")),"keep"],
            "star":4,"folders":["personal"],"filePath":original});
        f.probe.borrow_mut().items.push(item);
        Self {
            f,
            index,
            identity,
            original,
        }
    }

    fn writer(&self) -> Eagle {
        self.f.reopen_fixed()
    }
    fn item(&self) -> Value {
        self.f.probe.borrow().items[1].clone()
    }
    fn set_item(&self, item: &Value) {
        self.f.probe.borrow_mut().items[1] = item.clone();
    }
    fn plan(&self) -> Value {
        self.writer()
            .preflight_card(&self.identity, None, &view())
            .unwrap()
    }
    fn sync(&self, plan: &Value) -> Result<(), String> {
        self.writer()
            .sync_card(plan, &sha(&fs::read(&self.index).unwrap()))
    }
    fn publish(&self, plan: &Value) {
        let binding = json!({"objectId":"CARD","originRef":"42@v1","registrationKey":"fixture-key",
            "sha256":self.identity.sha256,"filename":self.identity.filename,"ref":"42@v1"});
        let mut reused = binding.clone();
        reused["ref"] = json!("73@v2");
        let rows = view().versions;
        let payload = json!({"itemId":"FIXED","parent":null,"seedTag":null,"manifest":{
            "schemaVersion":2,"libraryId":"fixture","relations":[],"idHighWater":73,"receipts":{},
            "currentByLineage":{"42":"73@v2"},
            "resources":[{"id":"42","lineageId":"42","versions":[{"id":"v1","parent":null,
                "snapshot":rows[0]["snapshot"],"file":binding}]},
                {"id":"73","lineageId":"42","versions":[{"id":"v2","parent":"42@v1",
                "snapshot":rows[1]["snapshot"],"file":reused}]}],"cardPlans":{"CARD":plan}
        }})
        .to_string();
        fs::write(&self.index,format!(r#"{{"format":"resource-records-fixed-index-v1","sha256":"{}","payload":{payload}}}"#,sha(payload.as_bytes()))).unwrap();
    }
}

fn view() -> CardView {
    let rows = [("42@v1","旧名",false),("73@v2","新名",true)].map(|(r,title,current)|
        json!({"ref":r,"snapshot":{"title":title,"tags":[],"collections":[],"uses":[],"body":"资料"},"current":current}));
    CardView {
        title: "新名".into(),
        versions: rows.into(),
    }
}

#[test]
fn lost_web_update_response_requires_same_card_readback_and_only_one_write() {
    let card = Card::new();
    let before = card.item();
    let plan = card.plan();
    assert_eq!(
        plan["expected"],
        json!({"title":before["name"],"annotation":before["annotation"]})
    );
    assert!(card.f.probe.borrow().web_updates.is_empty());
    card.publish(&plan);
    let fixed = fs::read(&card.index).unwrap();
    card.f.probe.borrow_mut().update_result = fixture::UpdateResult::ErrorAfterSave;
    card.sync(&plan).unwrap();
    assert!(card.f.probe.borrow().reads_after_update > 0);
    card.writer().verify_card(&plan).unwrap();
    card.sync(&plan).unwrap();
    let mut expected = before.clone();
    let mut note: Value = serde_json::from_str(before["annotation"].as_str().unwrap()).unwrap();
    note["versions"] = json!(view().versions);
    expected["annotation"] = json!(note.to_string());
    expected["name"] = json!("新名");
    assert_eq!(card.item(), expected);
    let probe = card.f.probe.borrow();
    assert_eq!(
        probe.web_updates,
        [json!({"id":"CARD","name":"新名","annotation":expected["annotation"]})]
    );
    assert_eq!(fs::read(&card.original).unwrap(), b"unchanged image");
    assert_eq!(fs::read(&card.index).unwrap(), fixed);
    assert_eq!((probe.adds, probe.replacements), (0, 0));
}

#[test]
fn echoed_update_is_not_confirmation_when_independent_get_still_shows_old_state() {
    let card = Card::new();
    let before = card.item();
    let plan = card.plan();
    card.publish(&plan);
    card.f.probe.borrow_mut().update_result = fixture::UpdateResult::EchoWithoutSave;
    assert!(card.sync(&plan).is_err());
    let p = card.f.probe.borrow();
    assert_eq!(p.web_updates.len(), 1);
    assert!(p.reads_after_update > 0);
    assert_eq!(card.item(), before);
    assert_eq!((p.adds, p.replacements), (0, 0));
}

#[test]
fn changed_display_before_web_update_is_not_overwritten() {
    let card = Card::new();
    let plan = card.plan();
    card.publish(&plan);
    for (key, value) in [("name", "hand edit"), ("annotation", "personal notes")] {
        let mut edited = card.item();
        edited["name"] = plan["expected"]["title"].clone();
        edited[key] = json!(value);
        card.set_item(&edited);
        assert!(card.sync(&plan).is_err());
        assert_eq!(card.item(), edited);
    }
    assert!(card.f.probe.borrow().web_updates.is_empty());
}

#[test]
fn wrong_web_library_refuses_before_card_update() {
    let card = Card::new();
    let before = card.item();
    let plan = card.plan();
    card.publish(&plan);
    let another = tempfile::tempdir().unwrap();
    card.f.probe.borrow_mut().switch_web_library_after_get = Some(another.path().to_path_buf());
    assert!(card.sync(&plan).unwrap_err().contains("WRONG_LIBRARY"));
    assert!(card.f.probe.borrow().web_updates.is_empty());
    assert_eq!(card.item(), before);
}

#[test]
fn original_five_field_note_upgrades_without_inventing_a_filename_or_registration_tag() {
    let mut card = Card::new();
    card.identity.filename = None;
    let mut item = card.item();
    let note = json!({"format":OBJECT_TAG,"libraryId":"fixture","ref":"42@v1",
        "key":"fixture-key","sha256":card.identity.sha256});
    item["annotation"] = json!(note.to_string());
    item["tags"] = json!([OBJECT_TAG, "keep"]);
    card.set_item(&item);
    let plan = card
        .writer()
        .preflight_card(&card.identity, None, &view())
        .unwrap();
    card.publish(&plan);
    card.sync(&plan).unwrap();
    let mut visible = card.item();
    assert_eq!(visible["tags"], item["tags"]);
    let mut decoded: Value = serde_json::from_str(visible["annotation"].as_str().unwrap()).unwrap();
    assert_eq!(
        decoded.as_object_mut().unwrap().remove("versions").unwrap(),
        json!(view().versions)
    );
    assert_eq!(decoded, note);
    visible["tags"]
        .as_array_mut()
        .unwrap()
        .push(json!(format!("rr-registration-{}", sha(b"fixture-key"))));
    card.set_item(&visible);
    assert!(card.writer().verify_card(&plan).is_err());
}

#[test]
fn legacy_missing_filename_requires_verified_original_basename() {
    let card = Card::new();
    let actual = card.original.with_file_name("42.png");
    fs::copy(&card.original, &actual).unwrap();
    let mut item = card.item();
    let mut note: Value = serde_json::from_str(item["annotation"].as_str().unwrap()).unwrap();
    note.as_object_mut().unwrap().remove("filename");
    item["annotation"] = json!(note.to_string());
    item["name"] = json!("42.png");
    item["filePath"] = json!(actual);
    card.set_item(&item);
    let plan = card.plan();
    card.publish(&plan);
    item["filePath"] = json!(card.original);
    card.set_item(&item);
    assert!(card.sync(&plan).is_err());
    assert!(card.f.probe.borrow().web_updates.is_empty());
    assert_eq!(card.item(), item);

    item["filePath"] = json!(actual);
    card.set_item(&item);
    card.sync(&plan).unwrap();
    let mut written: Value =
        serde_json::from_str(card.item()["annotation"].as_str().unwrap()).unwrap();
    assert_eq!(
        written.as_object_mut().unwrap().remove("versions"),
        Some(json!(view().versions))
    );
    assert_eq!(written, note);
    assert_eq!(card.f.probe.borrow().web_updates.len(), 1);
}

#[test]
fn display_update_requires_current_published_plan_and_matching_original_bytes() {
    let card = Card::new();
    let plan = card.plan();
    card.publish(&plan);
    let mut unapproved = plan.clone();
    unapproved["target"]["title"] = json!("not approved");
    assert!(card.sync(&unapproved).is_err());
    assert!(card.writer().sync_card(&plan, &"a".repeat(64)).is_err());
    // A saved plan is not authority for a card absent from the index's file bindings.
    let valid = fs::read(&card.index).unwrap();
    let envelope: Value = serde_json::from_slice(&valid).unwrap();
    let mut payload = envelope["payload"].clone();
    for r in payload["manifest"]["resources"].as_array_mut().unwrap() {
        r["versions"][0]["file"]["objectId"] = json!("ANOTHER");
    }
    let raw = payload.to_string();
    fs::write(
        &card.index,
        format!(
            r#"{{"format":"resource-records-fixed-index-v1","sha256":"{}","payload":{raw}}}"#,
            sha(raw.as_bytes())
        ),
    )
    .unwrap();
    assert!(card.sync(&plan).is_err());
    fs::write(&card.index, valid).unwrap();
    // An explicit V4 deletion wins even when v2 omits the flag. The old
    // display must not trigger a POST; an exact target is not a verified card.
    let original = card.item();
    let mut deleted = original.clone();
    deleted["isDeleted"] = json!(true);
    card.f.probe.borrow_mut().omit_web_deleted = true;
    card.set_item(&deleted);
    assert!(card.sync(&plan).unwrap_err().contains("DISPLAY_CONFLICT"));
    deleted["name"] = plan["target"]["title"].clone();
    deleted["annotation"] = plan["target"]["annotation"].clone();
    card.set_item(&deleted);
    assert!(card.writer().verify_card(&plan).is_err());
    deleted["filePath"] = json!(card.original.with_file_name("missing.media"));
    card.set_item(&deleted);
    assert!(
        card.writer()
            .verify_card(&plan)
            .unwrap_err()
            .contains("DISPLAY_CONFLICT")
    );
    card.set_item(&original);
    card.f.probe.borrow_mut().omit_web_deleted = false;
    fs::write(&card.original, b"different original").unwrap();
    assert!(card.sync(&plan).is_err());
    assert_eq!(card.item()["name"], "42");
    assert!(card.f.probe.borrow().web_updates.is_empty());
}

#[test]
fn preflight_rejects_unproven_names_notes_registration_markers_and_oversize_display() {
    let card = Card::new();
    let writer = card.writer();
    let item = card.item();
    let note: Value = serde_json::from_str(item["annotation"].as_str().unwrap()).unwrap();
    for (field, value) in [
        ("name", json!("arbitrary user title")),
        ("isDeleted", json!(true)),
        ("tags", json!([OBJECT_TAG, "keep"])),
        ("annotation", json!("personal notes")),
        ("annotation", {
            let mut n = note.clone();
            n["private"] = json!(true);
            json!(n.to_string())
        }),
        ("annotation", {
            let mut n = note.clone();
            n["libraryId"] = json!("other");
            json!(n.to_string())
        }),
    ] {
        let mut drift = item.clone();
        drift[field] = value;
        card.set_item(&drift);
        assert!(
            writer
                .preflight_card(&card.identity, None, &view())
                .is_err(),
            "{field}"
        );
        assert_eq!(card.item(), drift);
    }
    assert!(card.f.probe.borrow().web_updates.is_empty());
    let mut large = view();
    large.versions[1]["snapshot"]["body"] = json!("x".repeat(256 * 1024));
    assert!(
        writer
            .check_card_capacity(&card.identity, &large)
            .unwrap_err()
            .contains("DISPLAY_CAPACITY")
    );
}
