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
    pub(super) replacements: usize,
    pub(super) block_legacy_publication: bool,
    pub(super) replacement: Option<ReplaceFixture>,
    pub(super) fail_add_receipt: bool,
    pub(super) fail_before_add: bool,
    pub(super) lose_update_before_save: bool,
    pub(super) lose_update_receipt_after_save: bool,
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

impl Transport for Fake {
    fn can_publish_legacy_fixture(&self) -> bool {
        !self.0.borrow().block_legacy_publication
    }

    fn can_replace_index(&self) -> bool {
        self.0.borrow().replacement.is_some()
    }

    fn replace_index(&self, request: http::IndexReplacement<'_>) -> http::Replacement {
        let http::IndexReplacement {
            library,
            id,
            prior,
            source,
            ..
        } = request;
        let mut p = self.0.borrow_mut();
        p.replacements += 1;
        assert!(same_path(
            library,
            &canonical(&p.path, "fixture library").unwrap()
        ));
        assert!(!within(
            &canonical(source, "staged source").unwrap(),
            library
        ));
        let path = PathBuf::from(
            p.items.iter().find(|item| item["id"] == id).unwrap()["filePath"]
                .as_str()
                .unwrap(),
        );
        assert_eq!(sha(&fs::read(&path).unwrap()), prior);
        // Writes are confined to this test-owned TempDir, never an Eagle library.
        match p.replacement.unwrap() {
            ReplaceFixture::SaveWithoutReceipt => {
                fs::copy(source, path).unwrap();
                http::Replacement::Unconfirmed
            }
            ReplaceFixture::SaveWithTrailingNewline => {
                let mut bytes = fs::read(source).unwrap();
                bytes.push(b'\n');
                fs::write(path, bytes).unwrap();
                http::Replacement::Unconfirmed
            }
            ReplaceFixture::SaveWithDifferentObject => {
                save_with_different_object(&mut p, source, &path);
                http::Replacement::Unconfirmed
            }
            ReplaceFixture::RejectMissingSource => {
                let missing = source.with_file_name("missing-fixture.json");
                assert_eq!(
                    fs::read(missing).unwrap_err().kind(),
                    io::ErrorKind::NotFound
                );
                http::Replacement::Rejected
            }
            ReplaceFixture::RejectAfterDamage => {
                fs::write(path, b"damaged index").unwrap();
                http::Replacement::Rejected
            }
            ReplaceFixture::Unconfirmed => http::Replacement::Unconfirmed,
        }
    }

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

fn save_with_different_object(p: &mut Plugin, source: &Path, target: &Path) {
    let envelope: Value = serde_json::from_slice(&fs::read(source).unwrap()).unwrap();
    let mut payload = envelope["payload"].clone();
    let file = &mut payload["manifest"]["resources"][0]["versions"][0]["file"];
    let original_id = file["objectId"].as_str().unwrap();
    let mut substitute = p
        .items
        .iter()
        .find(|item| item["id"] == original_id)
        .unwrap()
        .clone();
    let original = substitute["filePath"].as_str().unwrap();
    let copied = target.with_file_name("SUBSTITUTE.media");
    fs::copy(original, &copied).unwrap();
    substitute["id"] = json!("SUBSTITUTE");
    substitute["filePath"] = json!(copied);
    substitute["thumbnailPath"] = json!(copied);
    p.items.push(substitute);
    file["objectId"] = json!("SUBSTITUTE");
    file["itemId"] = json!("SUBSTITUTE");
    let raw = payload.to_string();
    let hash = sha(raw.as_bytes());
    fs::write(
        target,
        format!(
            r#"{{"format":"resource-records-fixed-index-v1","sha256":"{hash}","payload":{raw}}}"#
        ),
    )
    .unwrap();
}

pub(super) struct Fixture {
    pub(super) tmp: tempfile::TempDir,
    pub(super) probe: Probe,
}

impl Fixture {
    pub(super) fn new() -> Self {
        // Use the physical path in bindings even when TEMP contains a Windows 8.3 alias.
        let temp_root = std::env::temp_dir().canonicalize().unwrap();
        let tmp = tempfile::tempdir_in(temp_root).unwrap();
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
