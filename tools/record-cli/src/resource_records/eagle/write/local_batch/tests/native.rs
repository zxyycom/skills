use super::*;
use crate::resource_records::eagle::{
    http::{CallError, Original, Tool, Transport},
    valid_item_id,
};
use std::{cell::RefCell, io::Cursor, rc::Rc};

struct NativeFixture {
    library: PathBuf,
    state: Rc<RefCell<NativeState>>,
}

#[derive(Default)]
struct NativeState {
    items: Vec<(Value, Vec<u8>, String)>,
    calls: usize,
    first_add_fault: Option<AddFault>,
    forbid_readback: bool,
    shift_main_revision: Option<PathBuf>,
}

#[derive(Clone, Copy)]
enum AddFault {
    NotSent,
    ReplyLost,
}

impl Transport for NativeFixture {
    fn call(&self, tool: Tool, params: Value) -> Result<Value, CallError> {
        let mut state = self.state.borrow_mut();
        assert!(
            !state.forbid_readback || state.calls == 0 || !matches!(tool, Tool::Get),
            "normal registration read metadata after Add"
        );
        match tool {
            Tool::AppInfo => Ok(json!({"libraryPath":self.library})),
            Tool::Get => {
                let items = state
                    .items
                    .iter()
                    .filter(|(item, _, _)| {
                        params["ids"]
                            .as_array()
                            .is_none_or(|ids| ids.contains(&item["id"]))
                            && params["tags"].as_array().is_none_or(|tags| {
                                tags.iter()
                                    .all(|tag| item["tags"].as_array().unwrap().contains(tag))
                            })
                    })
                    .map(|(item, _, _)| item)
                    .collect::<Vec<_>>();
                Ok(json!(items))
            }
            Tool::Add => {
                state.calls += 1;
                let fault = state.first_add_fault.take();
                if matches!(fault, Some(AddFault::NotSent)) {
                    return Err(CallError::NotSent("synthetic Add did not connect".into()));
                }
                let input = &params["items"][0];
                let path = Path::new(input["source"]["path"].as_str().unwrap());
                let bytes = fs::read(path).unwrap();
                let filename = path.file_name().unwrap().to_str().unwrap().to_owned();
                let id = format!("Native{}", state.calls);
                state.items.push((json!({"id":id,"isDeleted":false,"tags":input["tags"],"annotation":input["annotation"]}), bytes, filename));
                if let Some(path) = state.shift_main_revision.take() {
                    let index = LocalIndex::bind(&self.library, "demo", &path).unwrap();
                    let lock = index.edit().unwrap();
                    let mut bytes = lock.read().unwrap().unwrap().bytes;
                    bytes.push(b' ');
                    lock.write_bytes(bytes).unwrap();
                }
                if matches!(fault, Some(AddFault::ReplyLost)) {
                    return Err(CallError::Unconfirmed(
                        "synthetic response lost after Add".into(),
                    ));
                }
                Ok(json!([{"itemId":id,"success":true}]))
            }
            _ => panic!("batch attempted a display call"),
        }
    }

    fn original(&self, library: &Path, id: &str) -> Result<Original, String> {
        assert_eq!(library, self.library);
        assert!(valid_item_id(id));
        let state = self.state.borrow();
        assert!(
            !state.forbid_readback,
            "normal registration read Eagle bytes"
        );
        let (_, bytes, basename) = state
            .items
            .iter()
            .find(|(item, _, _)| item["id"] == id)
            .unwrap();
        Ok(Original::fixture(
            basename.clone(),
            bytes.len() as u64,
            Cursor::new(bytes.clone()),
        ))
    }
}

fn run_native(fixture: &Fixture, state: &Rc<RefCell<NativeState>>, request: &Request) -> Value {
    serde_json::to_value(
        apply_local(&fixture.index, request, &fixture.request, None, || {
            let library = fixture.index.library_path().to_owned();
            Eagle::build(
                &library,
                fixture.index.library_id(),
                Box::new(NativeFixture {
                    library: library.clone(),
                    state: state.clone(),
                }),
            )
        })
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn native_add_receipt_commits_without_readback_even_with_a_later_pack() {
    let fixture = Fixture::new(0);
    let request = Request::parse_eagle(
        "library_id: demo\noperations:\n- {action: register, ref: 'Asset@v1', title: Original, source: asset.bin}\n- {action: pack-create, ref: 'Pack@v1', title: Pack, members: [{id: asset, target: 'Asset@v1'}]}\n",
        &fixture.request,
        None,
    )
    .unwrap();
    let state = Rc::new(RefCell::new(NativeState {
        forbid_readback: true,
        ..Default::default()
    }));
    let report = run_native(&fixture, &state, &request);
    assert_eq!(report["status"], "applied", "{report}");
    assert_eq!(state.borrow().calls, 1);
    let evidence = &report["operations"][0]["evidence"];
    assert_eq!(evidence["importStatus"], "confirmed");
    assert_eq!(evidence["itemId"], "Native1");
    assert_eq!(evidence["originalVerified"], false);
    assert_eq!(evidence["localCommitted"], true);
    let snapshot = fixture.index.require().unwrap();
    assert_eq!(
        snapshot.manifest["resources"][0]["versions"][0]["file"]["objectId"],
        "Native1"
    );
    assert_eq!(
        snapshot.manifest["resources"][1]["versions"][0]["pack"],
        json!([{"id":"asset","target":"Asset@v1","sha256":sha(b"media")}])
    );
}

#[test]
fn definitely_unsent_native_add_can_retry_the_same_key() {
    let fixture = Fixture::new(0);
    let request = fixture.auto("not-sent", "");
    let state = Rc::new(RefCell::new(NativeState {
        first_add_fault: Some(AddFault::NotSent),
        ..Default::default()
    }));
    let before = fixture.index.require().unwrap().bytes;
    let stopped = run_native(&fixture, &state, &request);
    assert_eq!(
        stopped["operations"][0]["status"], "not-applied",
        "{stopped}"
    );
    assert_eq!(fixture.index.require().unwrap().bytes, before);
    assert!(state.borrow().items.is_empty());

    let retried = run_native(&fixture, &state, &request);
    assert_eq!(retried["status"], "applied", "{retried}");
    let native = state.borrow();
    assert_eq!(native.items.len(), 1);
    assert_eq!(
        retried["operations"][0]["evidence"]["itemId"],
        native.items[0].0["id"]
    );
}

#[test]
fn native_add_sends_marker_with_original_and_recovers_lost_response_by_id_and_bytes() {
    let fixture = Fixture::new(0);
    let request = fixture.auto("native", "");
    let state = Rc::new(RefCell::new(NativeState {
        first_add_fault: Some(AddFault::ReplyLost),
        ..Default::default()
    }));
    let invoke = |request: &Request| run_native(&fixture, &state, request);
    let lost = invoke(&request);
    assert_eq!(lost["operations"][0]["evidence"]["importStatus"], "unknown");
    assert_eq!(fixture.index.require().unwrap().manifest["idHighWater"], 0);
    {
        let mut state = state.borrow_mut();
        state.items[0].1 = b"damaged".to_vec();
    }
    let bad = invoke(&request);
    assert_eq!(bad["operations"][0]["evidence"]["importStatus"], "unknown");
    assert!(
        bad["reason"]
            .as_str()
            .unwrap()
            .contains("FINGERPRINT_MISMATCH")
    );
    assert_eq!(fixture.index.require().unwrap().manifest["idHighWater"], 0);
    state.borrow_mut().items[0].1 = b"media".to_vec();
    let recovered = invoke(&request);
    assert_eq!(recovered["operations"][0]["evidence"]["itemId"], "Native1");
    assert_eq!(
        recovered["operations"][0]["evidence"]["originalVerified"],
        true
    );
    assert_eq!(state.borrow().calls, 1);
    assert_eq!(recovered["status"], "applied", "{recovered}");
}

#[test]
fn confirmed_receipt_recovers_after_display_overwrites_note() {
    let fixture = Fixture::new(0);
    let snapshot = fixture.index.require().unwrap();
    let state = Rc::new(RefCell::new(NativeState {
        shift_main_revision: Some(fixture.request.with_file_name("main.json")),
        ..Default::default()
    }));
    let guarded = fixture.auto(
        "receipt",
        &format!(
            "expected_index_sha256: '{}'\n",
            snapshot.projection.revision
        ),
    );
    let stopped = run_native(&fixture, &state, &guarded);
    assert_eq!(
        stopped["operations"][0]["evidence"]["importStatus"], "confirmed",
        "{stopped}"
    );
    assert_eq!(
        stopped["operations"][0]["evidence"]["originalVerified"],
        false
    );
    let uncommitted = fixture.index.require().unwrap().bytes;
    let request = fixture.auto("receipt", "");
    {
        let mut live = state.borrow_mut();
        live.items[0].0["annotation"] = json!("# Displayed body");
        live.items[0].0["id"] = json!("WrongItem");
        live.items[0].2 = "renamed-in-Eagle.bin".into();
    }
    let wrong = run_native(&fixture, &state, &request);
    assert!(
        wrong["reason"]
            .as_str()
            .unwrap()
            .contains("confirmed item ID"),
        "{wrong}"
    );
    assert_eq!(fixture.index.require().unwrap().bytes, uncommitted);
    assert_eq!(
        wrong["operations"][0]["evidence"]["originalVerified"],
        false
    );
    state.borrow_mut().items[0].0["id"] = json!("Native1");
    state.borrow_mut().items[0].1 = b"changed bytes".to_vec();
    let wrong = run_native(&fixture, &state, &request);
    assert!(
        wrong["reason"]
            .as_str()
            .unwrap()
            .contains("FINGERPRINT_MISMATCH"),
        "{wrong}"
    );
    assert_eq!(fixture.index.require().unwrap().bytes, uncommitted);
    state.borrow_mut().items[0].1 = b"media".to_vec();
    let recovered = run_native(&fixture, &state, &request);
    assert_eq!(recovered["status"], "applied", "{recovered}");
    assert_eq!(recovered["operations"][0]["evidence"]["itemId"], "Native1");
    assert_eq!(
        recovered["operations"][0]["evidence"]["originalVerified"],
        true
    );
    assert_eq!(state.borrow().calls, 1);
}

#[test]
fn missing_receipt_and_note_cannot_reuse_or_reimport_tagged_item() {
    let fixture = Fixture::new(0);
    let request = fixture.auto("unknown", "");
    let state = Rc::new(RefCell::new(NativeState {
        first_add_fault: Some(AddFault::ReplyLost),
        ..Default::default()
    }));
    let lost = run_native(&fixture, &state, &request);
    assert_eq!(lost["operations"][0]["evidence"]["importStatus"], "unknown");
    let original_note = state.borrow().items[0].0["annotation"].clone();
    state.borrow_mut().items[0].0["annotation"] = json!("# Human body");
    let result = run_native(&fixture, &state, &request);
    assert_eq!(result["operations"][0]["status"], "unknown", "{result}");
    assert!(
        result["reason"]
            .as_str()
            .unwrap()
            .contains("do not reimport")
    );
    {
        let mut live = state.borrow_mut();
        live.items[0].0["annotation"] = original_note;
        live.items[0].0["tags"]
            .as_array_mut()
            .unwrap()
            .push(json!("rr-registration-conflicting-key"));
    }
    let ambiguous = run_native(&fixture, &state, &request);
    assert_eq!(
        ambiguous["operations"][0]["status"], "unknown",
        "{ambiguous}"
    );
    assert!(
        ambiguous["reason"]
            .as_str()
            .unwrap()
            .contains("ambiguous key marker")
    );
    assert_eq!(fixture.index.require().unwrap().manifest["idHighWater"], 0);
    assert_eq!(state.borrow().calls, 1);
}

#[test]
fn existing_exact_manifest_binding_verifies_without_display_note() {
    let fixture = Fixture::new(0);
    let state = Rc::new(RefCell::new(NativeState::default()));
    let request = |source| {
        Request::parse_eagle(&format!("library_id: demo\noperations:\n- {{action: register, ref: 'Asset@v1', title: Original, source: {source}}}\n"), &fixture.request, None).unwrap()
    };
    let first = run_native(&fixture, &state, &request("asset.bin"));
    assert_eq!(first["status"], "applied", "{first}");
    let saved = fixture.index.require().unwrap().bytes;
    state.borrow_mut().items[0].0["annotation"] = json!("# Displayed body");
    state.borrow_mut().items[0].2 = "renamed-in-Eagle.bin".into();
    let reused = run_native(&fixture, &state, &request("asset.bin"));
    assert_eq!(reused["status"], "applied", "{reused}");
    fs::write(fixture.request.with_file_name("different.bin"), b"media").unwrap();
    let wrong_name = run_native(&fixture, &state, &request("different.bin"));
    assert!(
        wrong_name["reason"]
            .as_str()
            .unwrap()
            .contains("source filename"),
        "{wrong_name}"
    );
    state.borrow_mut().items[0].0["tags"] = json!(["rr-registration-not-the-correct-key"]);
    let wrong_key = run_native(&fixture, &state, &request("asset.bin"));
    assert!(
        wrong_key["reason"].as_str().unwrap().contains("key marker"),
        "{wrong_key}"
    );
    assert_eq!(fixture.index.require().unwrap().bytes, saved);
    assert_eq!(state.borrow().calls, 1);
}

#[test]
fn committed_receipt_supplies_missing_indexed_name_after_display() {
    let fixture = Fixture::new(11);
    let state = Rc::new(RefCell::new(NativeState::default()));
    let first = run_native(&fixture, &state, &fixture.auto("handed-off", ""));
    assert_eq!(first["status"], "applied", "{first}");
    let mut manifest = fixture.index.require().unwrap().manifest;
    manifest["resources"][0]["versions"][0]["file"]
        .as_object_mut()
        .unwrap()
        .shift_remove("filename");
    manifest["receipts"]["handed-off"]["import"]["observedRef"] = json!("11@v1");
    let install = |m: &Value| fixture.index.edit().unwrap().write(m).unwrap();
    install(&manifest);
    {
        let mut live = state.borrow_mut();
        live.items[0].0["annotation"] = json!("# Displayed body");
        live.items[0].2 = "renamed-in-Eagle.bin".into();
    }
    let request = Request::parse_eagle(
        "library_id: demo\noperations:\n- {action: register, ref: '12@v1', title: Original, source: asset.bin}\n",
        &fixture.request,
        None,
    ).unwrap();
    let reused = run_native(&fixture, &state, &request);
    assert_eq!(reused["status"], "applied", "{reused}");
    for (field, wrong) in [
        ("itemId", json!("DifferentID")),
        ("registrationKey", json!("different-key")),
        ("sha256", json!(sha(b"different bytes"))),
        ("filename", json!("different.bin")),
        ("observedRef", json!("not-an-exact-ref")),
    ] {
        let mut bad = manifest.clone();
        bad["receipts"]["handed-off"]["import"][field] = wrong;
        let before = install(&bad);
        let rejected = run_native(&fixture, &state, &request);
        assert!(
            rejected["reason"]
                .as_str()
                .unwrap_or_default()
                .contains("OBJECT_CONFLICT"),
            "{field}: {rejected}"
        );
        assert_eq!(fixture.index.require().unwrap().bytes, before.bytes);
    }
    assert_eq!(state.borrow().calls, 1);
}
