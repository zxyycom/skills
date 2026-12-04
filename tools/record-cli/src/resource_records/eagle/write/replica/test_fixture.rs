use super::*;
use std::rc::Rc;

pub(super) const ITEM: &str = "FIXED-A";

pub(super) struct Fixture {
    pub(super) root: tempfile::TempDir,
    pub(super) local: LocalIndex,
    pub(super) library: PathBuf,
    pub(super) main: PathBuf,
}

impl Fixture {
    pub(super) fn new() -> Self {
        Self::with_library_name("not-opened.library")
    }

    pub(super) fn with_library_name(library_name: &str) -> Self {
        let root = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
        let library = root.path().join(library_name);
        let main = root.path().join("main.json");
        let local = LocalIndex::bind(&library, "demo", &main).unwrap();
        Self {
            root,
            library,
            main,
            local,
        }
    }

    pub(super) fn journal(&self, item: &str) -> Journal {
        self.journal_for(&self.local, item)
    }

    pub(super) fn journal_for(&self, local: &LocalIndex, item: &str) -> Journal {
        Journal::in_root(local, item, self.root.path()).unwrap()
    }

    pub(super) fn eagle(&self, sdk: Sdk) -> Eagle {
        Eagle::build(&self.library, "demo", Box::new(sdk)).unwrap()
    }

    pub(super) fn seed(&self, snapshot: &Value) -> String {
        self.local
            .edit()
            .unwrap()
            .write(snapshot)
            .unwrap()
            .projection
            .revision
    }

    pub(super) fn sync(&self, eagle: &Eagle, item: &str, expected: Option<&str>) -> Report {
        self.try_sync(&self.local, eagle, item, expected).unwrap()
    }

    pub(super) fn try_sync(
        &self,
        local: &LocalIndex,
        eagle: &Eagle,
        item: &str,
        expected: Option<&str>,
    ) -> Result<Report, String> {
        Sync {
            local,
            eagle,
            expected,
        }
        .run(self.journal_for(local, item))
    }

    pub(super) fn confirm(&self, eagle: &Eagle, display: bool) -> Report {
        confirm_from(&self.local, eagle, self.journal(ITEM), display).unwrap()
    }
}

#[derive(Default)]
pub(super) struct Target {
    pub(super) bytes: Vec<u8>,
    pub(super) reads: Vec<String>,
    pub(super) writes: Vec<String>,
    pub(super) display: Option<(PathBuf, Value)>,
    pub(super) display_calls: Vec<Tool>,
    pub(super) replacement_unavailable: bool,
    pub(super) guard: Option<String>,
    pub(super) defer_replace: bool,
    pub(super) in_flight_source: Option<PathBuf>,
}

pub(super) struct Sdk {
    pub(super) shared: Rc<RefCell<Target>>,
    pub(super) library_name: &'static str,
    pub(super) lose_reply: bool,
    pub(super) during_read: Option<Box<dyn Fn()>>,
    pub(super) during_write: Option<Box<dyn Fn()>>,
}

impl Sdk {
    pub(super) fn owned(shared: RefCell<Target>, lose_reply: bool) -> Self {
        Self {
            shared: Rc::new(shared),
            library_name: "not-opened.library",
            lose_reply,
            during_read: None,
            during_write: None,
        }
    }
}

pub(super) fn manifest(high: u64, name: &str, body: &str, bind: bool) -> Value {
    let mut version = json!({"id":"v1","parent":null,"snapshot":{"title":name,"tags":[],"collections":[],"uses":[],"body":body}});
    if bind {
        version["file"] = json!({"objectId":"MEDIA-A","ref":"A@v1","originRef":"A@v1","registrationKey":"fixture-A-v1","sha256":"a".repeat(64),"filename":"a.png"});
    }
    json!({"schemaVersion":2,"libraryId":"demo","idHighWater":high,
        "resources":[{"id":"A","title":name,"lineageId":"A","versions":[version]}],
        "relations":[],"receipts":{},"currentByLineage":{"A":"A@v1"}})
}

impl Transport for Sdk {
    fn replica_write_unavailable(&self) -> Option<String> {
        None
    }
    fn original(&self, library: &Path, id: &str) -> Result<Original, String> {
        assert_eq!(library.file_name().unwrap(), self.library_name);
        if let Some(hook) = &self.during_read {
            hook();
        }
        let mut target = self.shared.borrow_mut();
        target.reads.push(id.into());
        if target.in_flight_source.is_some() {
            return Err("Eagle original service BUSY: replacement in flight".into());
        }
        Ok(Original::fixture(
            "replica.json".into(),
            target.bytes.len() as u64,
            std::io::Cursor::new(target.bytes.clone()),
        ))
    }

    fn replace_replica(&self, offer: ReplaceRequest<'_>) -> ReplaceOutcome {
        assert_eq!(offer.library.file_name().unwrap(), self.library_name);
        let mut target = self.shared.borrow_mut();
        target.guard = offer.expected_sha256.map(str::to_owned);
        if target.replacement_unavailable {
            return ReplaceOutcome::NotInvoked("fixture: replacement not invoked".into());
        }
        target.writes.push(offer.item_id.into());
        if target.defer_replace {
            assert!(
                target
                    .in_flight_source
                    .replace(offer.source.into())
                    .is_none()
            );
        } else {
            target.bytes = fs::read(offer.source).unwrap();
        }
        drop(target);
        if let Some(hook) = &self.during_write {
            hook();
        }
        if self.lose_reply {
            ReplaceOutcome::Unknown("lost SDK reply".into())
        } else {
            ReplaceOutcome::Submitted
        }
    }

    fn call(&self, tool: Tool, params: Value) -> Result<Value, CallError> {
        let mut target = self.shared.borrow_mut();
        target.display_calls.push(tool);
        let (library, card) = target
            .display
            .as_mut()
            .ok_or_else(|| CallError::NotSent("synthetic display unavailable".into()))?;
        match tool {
            Tool::WebLibrary => Ok(json!({"path":library})),
            Tool::WebCard => {
                assert_eq!(params["id"], card["id"]);
                Ok(card.clone())
            }
            Tool::WebUpdate => {
                assert_eq!(params["id"], card["id"]);
                *card = params;
                Ok(json!({}))
            }
            _ => panic!("unexpected fixture call: {tool:?}"),
        }
    }
}
