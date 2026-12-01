//! Independently observable SDK writes and official reads of one temporary media card.
use super::*;
use crate::resource_records::eagle::service::{CardIdentity, CardView};

struct Card {
    host: Mailbox,
    identity: CardIdentity,
    state: PathBuf,
    original: PathBuf,
}

impl Card {
    fn new() -> Self {
        let host = Mailbox::new();
        let library = host.f.probe.borrow().path.clone();
        let original = library.join("42.media");
        let state = library.join(".fixture-card-CARD.json");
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
        fs::write(&state, item.to_string()).unwrap();
        Self {
            host,
            identity,
            state,
            original,
        }
    }

    fn writer(&self) -> Eagle {
        let mut e = self.host.f.reopen_fixed();
        // The SDK is a separate process. Official card_get sees its persisted
        // test state, not a pre-filled response or an echoed SDK receipt.
        let inner = std::mem::replace(&mut e.transport, Box::new(Loopback));
        e.transport = Box::new(OfficialRead {
            state: self.state.clone(),
            inner,
        });
        Companion::fixture(&mut e, self.host.dir.clone(), "FIXED");
        e
    }

    fn item(&self) -> Value {
        serde_json::from_slice(&fs::read(&self.state).unwrap()).unwrap()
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
        fs::write(&self.host.index,format!(r#"{{"format":"resource-records-fixed-index-v1","sha256":"{}","payload":{payload}}}"#,sha(payload.as_bytes()))).unwrap();
    }
}

struct OfficialRead {
    state: PathBuf,
    inner: Box<dyn Transport>,
}

impl Transport for OfficialRead {
    fn call(&self, tool: Tool, params: Value) -> Result<Value, String> {
        if matches!(tool, Tool::Get) && params["ids"] == json!(["CARD"]) {
            let bytes = fs::read(&self.state).map_err(|e| e.to_string())?;
            let item: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            return Ok(json!([item]));
        }
        self.inner.call(tool, params)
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
fn published_display_recovers_after_sdk_error_by_readback_without_replacing_or_importing() {
    let card = Card::new();
    let before = card.item();
    let plan = card
        .writer()
        .preflight_card(&card.identity, None, &view())
        .unwrap();
    assert_eq!(plan["expected"]["title"], "42");
    card.publish(&plan);
    let fixed = fs::read(&card.host.index).unwrap();
    let _sdk = card.host.host("lost-display-receipt");
    assert!(card.writer().verify_card(&plan).is_err());
    card.writer().sync_card(&plan).unwrap();
    card.writer().verify_card(&plan).unwrap();
    card.writer().sync_card(&plan).unwrap();

    let mut expected = before.clone();
    let mut note: Value = serde_json::from_str(before["annotation"].as_str().unwrap()).unwrap();
    note["versions"] = json!(view().versions);
    expected["annotation"] = json!(note.to_string());
    expected["name"] = json!("新名");
    assert_eq!(card.item(), expected);
    assert_eq!(
        fs::read_to_string(card.host.f.tmp.path().join("display-calls")).unwrap(),
        "CARD\n"
    );
    assert_eq!(fs::read(&card.original).unwrap(), b"unchanged image");
    assert_eq!(fs::read(&card.host.index).unwrap(), fixed);
    assert!(card.host.calls().is_empty());
    assert_eq!(card.host.f.probe.borrow().adds, 0);
}

#[test]
fn changed_display_at_sdk_boundary_is_not_overwritten() {
    let card = Card::new();
    let plan = card
        .writer()
        .preflight_card(&card.identity, None, &view())
        .unwrap();
    card.publish(&plan);
    let _sdk = card.host.host("edit-during-display");
    let err = card.writer().sync_card(&plan).unwrap_err();
    assert!(err.contains("DISPLAY_CONFLICT"), "{err}");
    assert_eq!(card.item()["name"], "hand edit");
    assert!(!card.host.f.tmp.path().join("display-calls").exists());
    assert!(card.host.calls().is_empty());
}

#[test]
fn binding_changed_during_final_card_read_refuses_before_save() {
    for mode in ["revoke-during-final-read", "rebind-during-final-read"] {
        let card = Card::new();
        let before = card.item();
        let plan = card
            .writer()
            .preflight_card(&card.identity, None, &view())
            .unwrap();
        card.publish(&plan);
        let _sdk = card.host.host(mode);
        let result = card.writer().sync_card(&plan);
        if mode == "revoke-during-final-read" {
            assert!(!card.host.config.exists());
        } else {
            let config: Value =
                serde_json::from_slice(&fs::read(&card.host.config).unwrap()).unwrap();
            assert_eq!(config["itemId"], "OTHER");
        }
        assert!(
            !card.host.f.tmp.path().join("display-calls").exists(),
            "{mode}: save called"
        );
        assert_eq!(card.item(), before);
        assert!(card.host.calls().is_empty());
        assert!(result.unwrap_err().contains("service refused: unavailable"));
    }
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
    fs::write(&card.state, item.to_string()).unwrap();
    let plan = card
        .writer()
        .preflight_card(&card.identity, None, &view())
        .unwrap();
    card.publish(&plan);
    let _sdk = card.host.host("normal");
    card.writer().sync_card(&plan).unwrap();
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
    fs::write(&card.state, visible.to_string()).unwrap();
    assert!(card.writer().verify_card(&plan).is_err());
}

#[test]
fn legacy_missing_filename_requires_verified_basename_at_sdk() {
    let card = Card::new();
    let actual = card.original.with_file_name("42.png");
    fs::copy(&card.original, &actual).unwrap();
    let mut item = card.item();
    let mut note: Value = serde_json::from_str(item["annotation"].as_str().unwrap()).unwrap();
    note.as_object_mut().unwrap().remove("filename");
    item["annotation"] = json!(note.to_string());
    item["name"] = json!("42.png");
    item["filePath"] = json!(actual);
    fs::write(&card.state, item.to_string()).unwrap();
    let eagle = card.writer();
    let plan = eagle.preflight_card(&card.identity, None, &view()).unwrap();
    card.publish(&plan);
    let _sdk = card.host.host("normal");
    let mut offer = plan.clone();
    offer["revision"] = json!(sha(&fs::read(&card.host.index).unwrap()));

    // Same item, bytes AND displayed filename; only the actual basename is
    // different. Bypass the CLI preflight and demand an independent SDK refusal.
    item["filePath"] = json!(card.original);
    fs::write(&card.state, item.to_string()).unwrap();
    assert!(eagle.transport.sync_card_display(&offer).is_err());
    assert!(!card.host.f.tmp.path().join("display-calls").exists());
    assert_eq!(card.item(), item);

    item["filePath"] = json!(actual);
    fs::write(&card.state, item.to_string()).unwrap();
    eagle.sync_card(&plan).unwrap();
    eagle.verify_card(&plan).unwrap();
    let mut written: Value =
        serde_json::from_str(card.item()["annotation"].as_str().unwrap()).unwrap();
    assert_eq!(
        written.as_object_mut().unwrap().remove("versions"),
        Some(json!(view().versions))
    );
    assert_eq!(written, note);
    assert_eq!(
        fs::read_to_string(card.host.f.tmp.path().join("display-calls")).unwrap(),
        "CARD\n"
    );
}

#[test]
fn display_service_requires_current_published_plan_and_matching_original_bytes() {
    let card = Card::new();
    let eagle = card.writer();
    let plan = eagle.preflight_card(&card.identity, None, &view()).unwrap();
    card.publish(&plan);
    let _sdk = card.host.host("normal");
    let mut offer = plan.clone();
    offer["revision"] = json!(sha(&fs::read(&card.host.index).unwrap()));
    let mut unapproved = offer.clone();
    unapproved["target"]["title"] = json!("not approved");
    // Call the transport directly: the SDK service must enforce policy even
    // when an IPC sender bypasses the Rust planner's checks.
    assert!(eagle.transport.sync_card_display(&unapproved).is_err());
    fs::write(&card.original, b"different original").unwrap();
    assert!(eagle.transport.sync_card_display(&offer).is_err());
    assert_eq!(card.item()["name"], "42");
    assert!(!card.host.f.tmp.path().join("display-calls").exists());
    assert!(card.host.calls().is_empty());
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
        fs::write(&card.state, drift.to_string()).unwrap();
        assert!(
            writer
                .preflight_card(&card.identity, None, &view())
                .is_err(),
            "{field}"
        );
        assert_eq!(card.item(), drift);
    }
    let mut large = view();
    large.versions[1]["snapshot"]["body"] = json!("x".repeat(256 * 1024));
    assert!(
        writer
            .check_card_capacity(&card.identity, &large)
            .unwrap_err()
            .contains("DISPLAY_CAPACITY")
    );
}
