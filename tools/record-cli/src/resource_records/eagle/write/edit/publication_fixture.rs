//! Isolated publication transport with persisted native cards for cold-copy tests.
use super::*;
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Probe {
    pub(super) path: PathBuf,
    pub(super) adds: usize,
    pub(super) replacements: usize,
    pub(super) fail_add_receipt: bool,
    pub(super) fail_before_add: bool,
    pub(super) hidden_by_id: Option<String>,
    pub(super) fail_tag_query: bool,
    pub(super) fail_display: bool,
    pub(super) web_updates: usize,
    pub(super) items: Vec<Value>,
}

impl Probe {
    fn matches_id(&self, ids: &Value, id: &Value) -> bool {
        ids.as_array()
            .is_none_or(|ids| ids.contains(id) && self.hidden_by_id.as_deref() != id.as_str())
    }
    fn get_items(&self, params: &Value) -> Value {
        json!(
            self.items
                .iter()
                .filter(|i| self.matches_id(&params["ids"], &i["id"])
                    && params["tags"].as_array().is_none_or(|tags| tags
                        .iter()
                        .all(|v| i["tags"].as_array().unwrap().contains(v))))
                .collect::<Vec<_>>()
        )
    }

    fn import(&mut self, input: &Value) -> Result<Value, String> {
        self.adds += 1;
        if self.fail_before_add {
            return Err("unconfirmed Add".into());
        }
        let source = Path::new(input["source"]["path"].as_str().unwrap());
        // A copied library carries its native cards, not this transport's counters.
        let id = (1..)
            .map(|n| format!("CARD-{n}"))
            .find(|id| !self.items.iter().any(|i| i["id"] == *id))
            .unwrap();
        let dest = self.path.join(format!("{id}.media"));
        fs::copy(source, &dest).unwrap();
        self.items.push(json!({"id":id,"name":source.file_stem().unwrap().to_str().unwrap(),"filePath":dest,"noThumbnail":true,"isDeleted":false,
            "tags":input["tags"],"annotation":input["annotation"]}));
        save_native(&self.path, self.items.last().unwrap());
        if self.fail_add_receipt {
            Err("simulated lost Add receipt".into())
        } else {
            Ok(json!([{"type":"path","success":true,"itemId":id}]))
        }
    }

    fn update_display(&mut self, params: &Value) -> Result<Value, String> {
        self.web_updates += 1;
        if self.fail_display {
            return Err("simulated Web API interruption before save".into());
        }
        let i = self
            .items
            .iter_mut()
            .find(|i| i["id"] == params["id"])
            .ok_or("card unavailable")?;
        i["name"] = params["name"].clone();
        i["annotation"] = params["annotation"].clone();
        save_native(&self.path, i);
        Ok(i.clone())
    }

    fn web_card(&self, params: &Value) -> Result<Value, http::CallError> {
        self.items
            .iter()
            .find(|i| i["id"] == params["id"] && self.hidden_by_id.as_deref() != i["id"].as_str())
            .cloned()
            .ok_or_else(|| http::CallError::Rejected("card unavailable".into()))
    }
}

pub(super) struct Fixture {
    pub(super) tmp: tempfile::TempDir,
    pub(super) probe: Rc<RefCell<Probe>>,
}
fn save_native(root: &Path, item: &Value) {
    let mut wire = item.clone();
    wire["filePath"] = json!(
        Path::new(item["filePath"].as_str().unwrap())
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
    );
    fs::write(
        root.join(format!("native-{}.json", item["id"].as_str().unwrap())),
        wire.to_string(),
    )
    .unwrap();
}
impl Fixture {
    pub(super) fn new() -> Self {
        let host = Self::empty_host();
        let index = host.probe.borrow().path.join("index.json");
        let raw=json!({"itemId":"FIXED","parent":null,"manifest":{"schemaVersion":2,"libraryId":"fixture","resources":[],"relations":[],"currentByLineage":{},"idHighWater":0,"receipts":{},"cardPlans":{}}}).to_string();
        fs::write(
            &index,
            format!(
                r#"{{"format":"resource-records-fixed-index-v1","sha256":"{}","payload":{raw}}}"#,
                sha(raw.as_bytes())
            ),
        )
        .unwrap();
        fs::write(
            host.tmp.path().join("unique-file-name.png"),
            b"durable input",
        )
        .unwrap();
        host
    }

    fn empty_host() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("isolated.library");
        fs::create_dir(&path).unwrap();
        let fixed =
            json!({"id":"FIXED","tags":[],"filePath":path.join("index.json"),"noThumbnail":true});
        Self {
            tmp,
            probe: Rc::new(RefCell::new(Probe {
                path,
                items: vec![fixed],
                ..Default::default()
            })),
        }
    }
    pub(super) fn reopen_fixed(&self) -> Eagle {
        let path = self.probe.borrow().path.clone();
        let mut e =
            Eagle::with_transport(&path, "fixture", Box::new(Wire(self.probe.clone()))).unwrap();
        e.fixed_index_id = Some("FIXED".into());
        e.fixture_cache_home = Some(self.tmp.path().join("cache"));
        e
    }

    pub(super) fn fetch(&self, endpoint: &str) -> Result<Value, String> {
        let e = self.reopen_fixed();
        let cache = self.tmp.path().join("fetch");
        crate::resource_records::cli::query_probe(
            &e,
            &e.library,
            &["fetch", endpoint, "--cache-dir", cache.to_str().unwrap()],
        )
    }

    pub(super) fn assert_fetch_bytes(&self, endpoint: &str, bytes: &[u8]) {
        let got = self.fetch(endpoint).unwrap();
        assert_eq!(got["ref"], endpoint);
        assert_eq!(got["sha256"], sha(bytes));
        assert_eq!(fs::read(got["path"].as_str().unwrap()).unwrap(), bytes);
    }

    pub(super) fn copy_library(&self) -> Self {
        let copy = Self::empty_host();
        let from = self.probe.borrow().path.clone();
        let to = copy.probe.borrow().path.clone();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            assert!(entry.file_type().unwrap().is_file());
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
        for entry in fs::read_dir(&to)
            .unwrap()
            .map(Result::unwrap)
            .filter(|e| e.file_name().to_string_lossy().starts_with("native-"))
        {
            let mut item: Value = serde_json::from_slice(&fs::read(entry.path()).unwrap()).unwrap();
            let local = item["filePath"].as_str().unwrap();
            assert_eq!(Path::new(local).components().count(), 1);
            item["filePath"] = json!(to.join(local));
            copy.probe.borrow_mut().items.push(item);
        }
        assert!(!copy.tmp.path().join("cache").exists());
        copy
    }
}
struct Wire(Rc<RefCell<Probe>>);
impl Transport for Wire {
    fn original(&self, library: &Path, id: &str) -> Result<http::Original, String> {
        let p = self.0.borrow();
        let item = p
            .items
            .iter()
            .find(|item| item["id"] == id && p.hidden_by_id.as_deref() != Some(id))
            .ok_or("Eagle ITEM_NOT_FOUND: fixture original")?;
        http::Original::fixture_item(library, item)
    }

    fn can_replace_index(&self) -> bool {
        true
    }
    fn replace_index(&self, req: http::IndexReplacement<'_>) -> http::Replacement {
        let mut p = self.0.borrow_mut();
        let dst = p.path.join("index.json");
        assert_eq!(req.id, "FIXED");
        assert_eq!(sha(&fs::read(&dst).unwrap()), req.prior);
        fs::copy(req.source, dst).unwrap();
        p.replacements += 1;
        http::Replacement::Unconfirmed
    }
    fn call(&self, tool: Tool, params: Value) -> Result<Value, http::CallError> {
        let mut p = self.0.borrow_mut();
        match tool {
            Tool::AppInfo => Ok(json!({"libraryPath":p.path})),
            Tool::Get if p.fail_tag_query && params["tags"].is_array() => {
                Err(http::CallError::Unconfirmed("tag query unavailable".into()))
            }
            Tool::Get => Ok(p.get_items(&params)),
            Tool::Add => p
                .import(&params["items"][0])
                .map_err(http::CallError::Unconfirmed),
            Tool::WebLibrary => Ok(json!({"path":p.path})),
            Tool::WebCard => p.web_card(&params),
            Tool::WebUpdate => p
                .update_display(&params)
                .map_err(http::CallError::Unconfirmed),
        }
    }
}
