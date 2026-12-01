//! Transport calls and injected Eagle outcomes; the parent owns all fixture state.
use super::*;

impl Transport for Fake {
    fn sync_card_display(&self, offer: &Value) -> Result<(), String> {
        let mut p = self.0.borrow_mut();
        if p.share_cards_with_sdk || p.replacement.is_none() {
            return Err("fixture has no in-memory display writer".into());
        }
        let id = offer["identity"]["itemId"]
            .as_str()
            .ok_or("missing media ID")?;
        let published = fixture_published_card(&p, id, offer)?;
        let item = p
            .items
            .iter_mut()
            .find(|i| i["id"] == id)
            .ok_or("fixture media missing")?;
        if !item["tags"]
            .as_array()
            .is_some_and(|tags| tags.iter().any(|t| t == OBJECT_TAG))
            || item["isDeleted"] != false
        {
            return Err("fixture target is not a managed media card".into());
        }
        let actual = json!({"title":item["name"],"annotation":item["annotation"]});
        if actual == published["target"] {
            return Ok(());
        }
        if actual != published["expected"] {
            return Err("fixture display CAS conflict".into());
        }
        let title = published["target"]["title"]
            .as_str()
            .ok_or("invalid target title")?;
        let annotation = published["target"]["annotation"]
            .as_str()
            .ok_or("invalid target annotation")?;
        item["name"] = json!(title);
        item["annotation"] = json!(annotation);
        Ok(())
    }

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
                p.read_shared_cards()?;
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
                let item = json!({"id":id,"name":src.file_stem().and_then(|n|n.to_str()).unwrap(),
                    "isDeleted":false,"tags":input["tags"],"annotation":input["annotation"],
                    "filePath":copied,"thumbnailPath":copied,"noThumbnail":true});
                p.record_import(item)?;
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

fn fixture_published_card(p: &Plugin, id: &str, offer: &Value) -> Result<Value, String> {
    if id == "FIXED" || !valid_item_id(id) {
        return Err("invalid fixture display locator".into());
    }
    let index = p
        .items
        .iter()
        .find(|i| i["id"] == "FIXED")
        .ok_or("fixture fixed item missing")?;
    let bytes = fs::read(
        index["filePath"]
            .as_str()
            .ok_or("missing fixture index path")?,
    )
    .map_err(|e| e.to_string())?;
    let mut plan = offer.clone();
    if plan.as_object_mut().and_then(|o| o.remove("revision")) != Some(json!(sha(&bytes))) {
        return Err("stale fixture display revision".into());
    }
    let envelope: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let manifest = &envelope["payload"]["manifest"];
    if manifest["libraryId"] != plan["libraryId"] || manifest["cardPlans"].get(id) != Some(&plan) {
        return Err("display is not the current published fixture plan".into());
    }
    Ok(plan)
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
