use super::*;
use std::{cell::RefCell, rc::Rc};

pub(super) const LIB: &str = "fixture-library";
pub(super) const KEY: &str = "fixture-registration";
pub(super) const DIGEST: &str = "1111111111111111111111111111111111111111111111111111111111111111";
pub(super) const REQUEST_HASH: &str =
    "2222222222222222222222222222222222222222222222222222222222222222";

#[derive(Clone, Copy)]
pub(super) enum Behavior {
    RejectOver(usize),
    NotSent,
    SaveThenDisconnect,
    TruncateAt(usize),
}

#[derive(Default)]
pub(super) struct Native {
    library: PathBuf,
    pub(super) items: BTreeMap<String, Value>,
    pub(super) attempts: Vec<Value>,
    pub(super) behaviors: BTreeMap<String, Behavior>,
    pub(super) switch_after_get: bool,
}

#[derive(Clone, Default)]
pub(super) struct Fixture(pub(super) Rc<RefCell<Native>>);

impl Fixture {
    pub(super) fn new() -> (Self, Eagle, tempfile::TempDir) {
        let fixture = Self::default();
        let temp = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
        let library = temp.path().join("fixture.library");
        fs::create_dir(&library).unwrap();
        fixture.0.borrow_mut().library = library.canonicalize().unwrap();
        let mut eagle = Eagle::with_transport(&library, LIB, Box::new(fixture.clone())).unwrap();
        eagle.fixed_index_id = Some("FIXED".into());
        // Metadata-only sync must work after the fixture library directory
        // disappears; neither target nor original needs to be probed on disk.
        fs::remove_dir(&library).unwrap();
        (fixture, eagle, temp)
    }

    pub(super) fn add(&self, id: &str, annotation: &str, tags: Value) {
        self.0.borrow_mut().items.insert(
            id.into(),
            json!({
                "id":id,"name":"hand edited","annotation":annotation,"tags":tags,
                "folders":["untouched"],"star":5,"filePath":"intentionally-unavailable.png"
            }),
        );
    }
}

impl Transport for Fixture {
    fn call(&self, tool: Tool, params: Value) -> Result<Value, CallError> {
        let mut native = self.0.borrow_mut();
        match tool {
            Tool::AppInfo => Ok(json!({"libraryPath":native.library})),
            Tool::WebLibrary => Ok(json!({"path":native.library})),
            Tool::WebCard => {
                let item = native
                    .items
                    .get(params["id"].as_str().unwrap())
                    .cloned()
                    .ok_or_else(|| CallError::Rejected("missing item".into()));
                if std::mem::take(&mut native.switch_after_get) {
                    native.library = native.library.with_file_name("different.library");
                }
                item
            }
            Tool::WebUpdate => native.update(params),
            _ => panic!("unexpected non-metadata call {tool:?}"),
        }
    }
}

impl Native {
    fn update(&mut self, params: Value) -> Result<Value, CallError> {
        let id = params["id"].as_str().unwrap();
        self.attempts.push(params.clone());
        let behavior = self.behaviors.get(id).copied();
        match behavior {
            Some(Behavior::NotSent) => return Err(CallError::NotSent("not connected".into())),
            Some(Behavior::RejectOver(limit))
                if params["annotation"].as_str().unwrap().chars().count() > limit =>
            {
                return Err(CallError::Rejected("annotation too large".into()));
            }
            _ => {}
        }
        let item = self.items.get_mut(id).unwrap();
        for (key, value) in params.as_object().unwrap() {
            item[key] = value.clone();
        }
        match behavior {
            Some(Behavior::SaveThenDisconnect) => {
                Err(CallError::Unconfirmed("disconnected".into()))
            }
            Some(Behavior::TruncateAt(limit)) => {
                item["annotation"] = json!(
                    params["annotation"]
                        .as_str()
                        .unwrap()
                        .chars()
                        .take(limit)
                        .collect::<String>()
                );
                Ok(params) // Echoed response, distinct from independent readback.
            }
            _ => Ok(params),
        }
    }
}
