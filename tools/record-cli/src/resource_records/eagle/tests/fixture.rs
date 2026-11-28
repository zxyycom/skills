//! Fake Eagle transport with real, test-owned original files.

use super::*;
use std::{cell::RefCell, rc::Rc};

type Probe = Rc<RefCell<Plugin>>;

#[derive(Default)]
pub(super) struct Plugin {
    pub(super) path: PathBuf,
    pub(super) items: Vec<Value>,
    pub(super) gets: Vec<Value>,
    pub(super) adds: usize,
    pub(super) updates: usize,
    pub(super) fail_add_receipt: bool,
    pub(super) fail_before_add: bool,
    pub(super) lose_update_before_save: bool,
    pub(super) lose_update_receipt_after_save: bool,
}

struct Fake(Probe);

impl Transport for Fake {
    fn call(&self, tool: Tool, params: Value) -> Result<Value, String> {
        let mut p = self.0.borrow_mut();
        match tool {
            Tool::AppInfo => {
                assert_eq!(params, json!({"property":"libraryPath"}));
                Ok(json!({"libraryPath":p.path}))
            }
            Tool::Get => {
                p.gets.push(params.clone());
                let filtered = p.items.iter().filter(|item| {
                    params["ids"]
                        .as_array()
                        .is_none_or(|ids| ids.contains(&item["id"]))
                        && params["tags"].as_array().is_none_or(|tags| {
                            tags.iter()
                                .all(|tag| item["tags"].as_array().unwrap().contains(tag))
                        })
                });
                Ok(json!(
                    filtered
                        .skip(params["offset"].as_u64().unwrap_or(0) as usize)
                        .take(params["limit"].as_u64().unwrap_or(100) as usize)
                        .collect::<Vec<_>>()
                ))
            }
            Tool::Add => {
                p.adds += 1;
                if p.fail_before_add {
                    return Err("receipt lost before visibility".into());
                }
                let input = &params["items"][0];
                let src = PathBuf::from(input["source"]["path"].as_str().unwrap());
                assert_eq!(input["source"]["type"], "path");
                assert!(!within(
                    &canonical(&src, "test source").unwrap(),
                    &canonical(&p.path, "test library").unwrap()
                ));
                let id = format!("CREATED-{}", p.adds);
                let copied = p.path.join(format!("{id}.media"));
                fs::copy(&src, &copied).unwrap();
                p.items.push(
                    json!({"id":id,"tags":input["tags"],"annotation":input["annotation"],
                    "filePath":copied,"thumbnailPath":copied,"noThumbnail":true}),
                );
                if p.fail_add_receipt {
                    return Err("receipt lost after save".into());
                }
                Ok(json!([{"type":"path","success":true,"itemId":id}]))
            }
            Tool::Update => {
                p.updates += 1;
                if p.lose_update_before_save {
                    return Err("write interrupted before pointer update".into());
                }
                let input = &params["items"][0];
                let item = p.items.iter_mut().find(|i| i["id"] == input["id"]).unwrap();
                for field in ["tags", "annotation"] {
                    if input.get(field).is_some() {
                        item[field] = input[field].clone();
                    }
                }
                if p.lose_update_receipt_after_save {
                    return Err("pointer updated, but receipt lost".into());
                }
                Ok(json!([{"id":input["id"],"success":true}]))
            }
        }
    }
}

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
