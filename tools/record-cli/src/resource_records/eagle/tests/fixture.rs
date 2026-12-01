//! Fake Eagle transport with real, test-owned original files.

use super::*;
use std::collections::HashMap;
use std::{cell::RefCell, rc::Rc};

type Probe = Rc<RefCell<Plugin>>;

#[derive(Default)]
pub(super) struct Plugin {
    pub(super) path: PathBuf,
    pub(super) items: Vec<Value>,
    pub(super) gets: Vec<Value>,
    pub(super) adds: usize,
    pub(super) updates: usize,
    pub(super) replacements: usize,
    pub(super) block_legacy_publication: bool,
    pub(super) replacement: Option<ReplaceFixture>,
    pub(super) fail_add_receipt: bool,
    pub(super) fail_before_add: bool,
    pub(super) lose_update_before_save: bool,
    pub(super) lose_update_receipt_after_save: bool,
    // Node-hosted SDK fixtures read/write these same TempDir card records.
    // Other tests deliberately edit items in memory to simulate user changes.
    pub(super) share_cards_with_sdk: bool,
    sdk_cards: HashMap<String, PathBuf>,
}

#[derive(Clone, Copy)]
pub(super) enum ReplaceFixture {
    SaveWithoutReceipt,
    SaveWithTrailingNewline,
    SaveWithDifferentObject,
    RejectMissingSource,
    RejectAfterDamage,
    Unconfirmed,
}

struct Fake(Probe);

impl Plugin {
    fn record_import(&mut self, item: Value) -> Result<(), String> {
        if self.share_cards_with_sdk
            && item["tags"]
                .as_array()
                .is_some_and(|tags| tags.iter().any(|tag| tag == OBJECT_TAG))
        {
            let id = item["id"].as_str().expect("fixture item ID");
            assert!(valid_item_id(id));
            let path = self.path.join(format!(".fixture-card-{id}.json"));
            fs::write(&path, item.to_string()).map_err(|e| e.to_string())?;
            self.sdk_cards.insert(id.to_owned(), path);
        }
        self.items.push(item);
        Ok(())
    }

    fn read_shared_cards(&mut self) -> Result<(), String> {
        for current in &mut self.items {
            if let Some(path) = current["id"].as_str().and_then(|id| self.sdk_cards.get(id)) {
                let bytes = fs::read(path).map_err(|e| format!("read fixture SDK card: {e}"))?;
                let item: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                if item["id"] != current["id"] {
                    return Err("fixture SDK card identity changed".into());
                }
                *current = item;
            }
        }
        Ok(())
    }
}

mod transport;

pub(super) struct Fixture {
    pub(super) tmp: tempfile::TempDir,
    pub(super) probe: Probe,
}

impl Fixture {
    pub(super) fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test.library");
        fs::create_dir(&path).unwrap();
        Self {
            tmp,
            probe: Rc::new(RefCell::new(Plugin {
                path,
                ..Plugin::default()
            })),
        }
    }

    pub(super) fn writable_fixed(resources: Value) -> Self {
        let f = Self::new();
        f.fixed(
            &json!({"schemaVersion":1,"libraryId":"fixture","resources":resources,"relations":[]}),
        );
        f.probe.borrow_mut().replacement = Some(ReplaceFixture::SaveWithoutReceipt);
        f
    }

    pub(super) fn reopen(&self) -> Eagle {
        self.open_with_id("fixture")
    }

    pub(super) fn open_with_id(&self, library_id: &str) -> Eagle {
        let target = self.probe.borrow().path.clone();
        let mut eagle =
            Eagle::with_transport(&target, library_id, Box::new(Fake(self.probe.clone()))).unwrap();
        eagle.fixture_cache_home = Some(self.tmp.path().join("stable-cache"));
        eagle
    }

    pub(super) fn fixed(&self, manifest: &Value) -> PathBuf {
        let mut p = self.probe.borrow_mut();
        let path = p.path.join("index.json");
        let payload = json!({"itemId":"FIXED","parent":null,"manifest":manifest}).to_string();
        let hash = sha(payload.as_bytes());
        fs::write(&path, format!(r#"{{"format":"resource-records-fixed-index-v1","sha256":"{hash}","payload":{payload}}}"#)).unwrap();
        p.items.push(
            json!({"id":"FIXED","tags":[],"filePath":path,"thumbnailPath":path,"noThumbnail":true}),
        );
        path
    }

    pub(super) fn reopen_fixed(&self) -> Eagle {
        let mut eagle = self.reopen();
        eagle.fixed_index_id = Some("FIXED".into());
        eagle
    }

    pub(super) fn add_legacy(&self, earlier: Option<&str>, manifest: &Value) -> String {
        let mut p = self.probe.borrow_mut();
        let id = format!("LEGACY-{}", p.items.len());
        let file = p.path.join(format!("{id}.json"));
        let bytes = format!(
            "{}\n",
            json!({"format":"resource-next-snapshot-v1","parent":earlier,"manifest":manifest})
        );
        let hash = sha(bytes.as_bytes());
        fs::write(&file, bytes).unwrap();
        let note = json!({"format":"resource-next-eagle-record-v1","libraryId":"fixture","key":format!("snapshot:{hash}"),"sha256":hash});
        p.items.push(json!({"id":id,"tags":["resource-next-record-v1","preserved"],"filePath":file,"annotation":note.to_string()}));
        hash
    }

    pub(super) fn source(&self) -> Source {
        let path = self.tmp.path().join("unique-file-name.png");
        fs::write(&path, b"exact source bytes").unwrap();
        Source {
            path,
            sha256: sha(b"exact source bytes"),
        }
    }

    pub(super) fn cache_file(&self) -> PathBuf {
        fs::read_dir(self.tmp.path().join("stable-cache"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("resource-records-eagle-")
            })
            .unwrap()
    }
}
