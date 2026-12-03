//! Transport calls and injected Eagle outcomes; the parent owns all fixture state.
use super::*;

impl Transport for Fake {
    fn original(&self, library: &Path, id: &str) -> Result<http::Original, String> {
        let mut p = self.0.borrow_mut();
        if !same_path(library, &p.path) {
            return Err("Eagle WRONG_LIBRARY: fixture active path differs from target".into());
        }
        p.gets.push(json!({"ids":[id]}));
        let item = p
            .items
            .iter()
            .find(|item| item["id"] == id)
            .ok_or("Eagle ITEM_NOT_FOUND: fixture original")?;
        http::Original::fixture_item(library, item)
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

    fn call(&self, tool: Tool, params: Value) -> Result<Value, http::CallError> {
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
                let item = json!({"id":id,"name":src.file_stem().and_then(|n|n.to_str()).unwrap(),
                    "isDeleted":false,"tags":input["tags"],"annotation":input["annotation"],
                    "filePath":copied,"thumbnailPath":copied,"noThumbnail":true});
                p.items.push(item);
                if p.fail_add_receipt {
                    return Err(http::CallError::Unconfirmed(
                        "receipt lost after save".into(),
                    ));
                }
                Ok(json!([{"type":"path","success":true,"itemId":id}]))
            }
            Tool::WebLibrary => {
                assert_eq!(params, json!({}));
                Ok(json!({"path":p.web_library.as_ref().unwrap_or(&p.path)}))
            }
            Tool::WebCard => {
                p.web_card_reads += 1;
                assert_eq!(params, json!({"id":params["id"]}));
                if !p.web_updates.is_empty() {
                    p.reads_after_update += 1;
                }
                if let Some(next) = p.switch_web_library_after_get.take() {
                    p.web_library = Some(next);
                }
                let mut card = p
                    .items
                    .iter()
                    .find(|i| i["id"] == params["id"])
                    .cloned()
                    .ok_or_else(|| http::CallError::Rejected("unknown card".into()))?;
                if p.omit_web_deleted {
                    card.as_object_mut().unwrap().remove("isDeleted");
                }
                Ok(card)
            }
            Tool::WebUpdate => update_card(&mut p, params),
        }
    }
}

fn update_card(p: &mut Plugin, params: Value) -> Result<Value, http::CallError> {
    // v2 is an update by ID, not a server-side compare-and-swap.
    assert!(
        params
            .as_object()
            .unwrap()
            .keys()
            .all(|k| ["id", "name", "annotation"].contains(&k.as_str()))
    );
    let result = p.update_result;
    if matches!(result, UpdateResult::NotSent) {
        return Err(http::CallError::NotSent("fixture connect failed".into()));
    }
    p.web_updates.push(params.clone());
    if matches!(result, UpdateResult::Rejected) {
        return Err(http::CallError::Rejected("fixture update rejected".into()));
    }
    let item = p
        .items
        .iter_mut()
        .find(|i| i["id"] == params["id"])
        .ok_or_else(|| http::CallError::Rejected("unknown card".into()))?;
    let mut reply = item.clone();
    reply["name"] = params["name"].clone();
    if let Some(annotation) = params.get("annotation") {
        reply["annotation"] = annotation.clone();
    }
    if !matches!(result, UpdateResult::EchoWithoutSave) {
        *item = reply.clone();
    }
    if matches!(result, UpdateResult::ErrorAfterSave) {
        Err(http::CallError::Unconfirmed("lost update response".into()))
    } else {
        Ok(reply)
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
