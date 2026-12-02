//! Name-only repairs and legacy display evidence.
use super::*;

fn name_fixture() -> Card {
    name_fixture_with_plan(false)
}

fn name_fixture_with_plan(keep_plan: bool) -> Card {
    let card = Card::new();
    let plan = card.plan();
    card.publish(&plan);
    let mut envelope: Value = serde_json::from_slice(&fs::read(&card.index).unwrap()).unwrap();
    envelope["payload"]["manifest"]["resources"][0]["title"] = json!("旧名");
    envelope["payload"]["manifest"]["resources"][1]["title"] = json!("新名");
    if !keep_plan {
        envelope["payload"]["manifest"]["cardPlans"] = json!({});
    }
    let payload = envelope["payload"].to_string();
    envelope["sha256"] = json!(sha(payload.as_bytes()));
    fs::write(&card.index, envelope.to_string()).unwrap();
    card
}

#[test]
fn sync_name_does_not_change_pending_display_receipt_or_annotation() {
    let card = name_fixture_with_plan(true);
    let before = card.item();
    let index = fs::read(&card.index).unwrap();
    card.f.probe.borrow_mut().web_card_reads = 0;
    card.writer().sync_name("42@v1").unwrap();
    assert_eq!(card.item()["name"], "新名");
    assert_eq!(card.item()["annotation"], before["annotation"]);
    assert_eq!(fs::read(&card.index).unwrap(), index);
    assert_eq!(
        card.f.probe.borrow().web_updates,
        [json!({"id":"CARD","name":"新名"})]
    );
    assert_eq!(card.f.probe.borrow().web_card_reads, 0);
    let envelope: Value = serde_json::from_slice(&index).unwrap();
    assert!(
        card.writer()
            .verify_card(&envelope["payload"]["manifest"]["cardPlans"]["CARD"])
            .is_err()
    );
}

#[test]
fn sync_name_repairs_number_after_old_plan_completed() {
    let card = name_fixture_with_plan(true);
    let envelope: Value = serde_json::from_slice(&fs::read(&card.index).unwrap()).unwrap();
    card.sync(&envelope["payload"]["manifest"]["cardPlans"]["CARD"])
        .unwrap();
    let mut item = card.item();
    let annotation = item["annotation"].clone();
    item["name"] = json!("42");
    card.set_item(&item);
    card.f.probe.borrow_mut().web_updates.clear();
    card.writer().sync_name("42@v1").unwrap();
    assert_eq!(card.item()["name"], "新名");
    assert_eq!(card.item()["annotation"], annotation);
    assert_eq!(
        card.f.probe.borrow().web_updates,
        [json!({"id":"CARD","name":"新名"})]
    );
}

#[test]
fn sync_name_uses_current_shared_title_without_changing_index_or_annotation() {
    let card = name_fixture();
    let before = card.item();
    let index = fs::read(&card.index).unwrap();
    // Original bytes need not be available to a name-only repair.
    fs::write(&card.original, b"different bytes").unwrap();
    let result = card.writer().sync_name("42@v1/main").unwrap();
    assert_eq!(result["name"], "新名");
    let mut expected = before;
    expected["name"] = json!("新名");
    assert_eq!(card.item(), expected);
    assert_eq!(fs::read(&card.index).unwrap(), index);
    let p = card.f.probe.borrow();
    assert_eq!(p.web_updates, [json!({"id":"CARD","name":"新名"})]);
    assert_eq!((p.adds, p.replacements, p.reads_after_update), (0, 0, 0));
}

#[test]
fn sync_name_does_not_retry_failed_response_or_write_for_wrong_library() {
    let card = name_fixture();
    card.f.probe.borrow_mut().web_library = Some(card.f.tmp.path().to_path_buf());
    assert!(
        card.writer()
            .sync_name("42@v1")
            .unwrap_err()
            .contains("WRONG_LIBRARY")
    );
    assert!(card.f.probe.borrow().web_updates.is_empty());
    card.f.probe.borrow_mut().web_library = None;
    card.f.probe.borrow_mut().update_result = fixture::UpdateResult::ErrorAfterSave;
    assert!(
        card.writer()
            .sync_name("42@v1")
            .unwrap_err()
            .contains("WRITE_OUTCOME_UNKNOWN")
    );
    assert_eq!(card.f.probe.borrow().web_updates.len(), 1);
    assert_eq!(card.f.probe.borrow().reads_after_update, 0);
    assert_eq!(card.item()["name"], "新名");

    for (outcome, expected, writes) in [
        (fixture::UpdateResult::NotSent, "WRITE_NOT_APPLIED", 0),
        (fixture::UpdateResult::Rejected, "WRITE_REJECTED", 1),
    ] {
        let card = name_fixture();
        let before = card.item();
        let index = fs::read(&card.index).unwrap();
        card.f.probe.borrow_mut().update_result = outcome;
        card.f.probe.borrow_mut().web_card_reads = 0;
        let error = card.writer().sync_name("42@v1").unwrap_err();
        assert!(error.contains(expected), "{error}");
        assert_eq!(card.item(), before);
        assert_eq!(fs::read(&card.index).unwrap(), index);
        let p = card.f.probe.borrow();
        assert_eq!(p.web_updates.len(), writes);
        assert_eq!(p.web_card_reads, 0);
        if writes == 1 {
            assert_eq!(p.web_updates[0], json!({"id":"CARD","name":"新名"}));
        }
    }
}

#[test]
fn sync_name_rejects_ambiguous_shared_history_without_current_title() {
    let card = name_fixture();
    let mut envelope: Value = serde_json::from_slice(&fs::read(&card.index).unwrap()).unwrap();
    envelope["payload"]["manifest"]["currentByLineage"] = json!({});
    let payload = envelope["payload"].to_string();
    envelope["sha256"] = json!(sha(payload.as_bytes()));
    fs::write(&card.index, envelope.to_string()).unwrap();
    assert!(
        card.writer()
            .sync_name("42@v1")
            .unwrap_err()
            .contains("AMBIGUOUS_REFERENCE")
    );
    assert!(card.f.probe.borrow().web_updates.is_empty());

    // Equal titles would otherwise let an invalid current pointer fall back
    // to the shared historical title and update the card.
    let card = name_fixture();
    let before = card.item();
    let mut envelope: Value = serde_json::from_slice(&fs::read(&card.index).unwrap()).unwrap();
    envelope["payload"]["manifest"]["resources"][0]["versions"][0]["snapshot"]["title"] =
        json!("新名");
    envelope["payload"]["manifest"]["currentByLineage"]["42"] = json!("42@v999");
    let payload = envelope["payload"].to_string();
    envelope["sha256"] = json!(sha(payload.as_bytes()));
    fs::write(&card.index, envelope.to_string()).unwrap();
    let error = card.writer().sync_name("42@v1").unwrap_err();
    assert!(error.contains("currentByLineage"), "{error}");
    assert!(card.f.probe.borrow().web_updates.is_empty());
    assert_eq!(card.item(), before);
}

#[test]
fn sync_name_overwrites_manual_name_without_reading_or_changing_annotation() {
    let card = name_fixture();
    let mut item = card.item();
    item["name"] = json!("personal name");
    item["annotation"] = json!("任意手写资料，不是 JSON");
    item["tags"] = json!(["personal"]);
    card.set_item(&item);
    card.f.probe.borrow_mut().web_card_reads = 0;
    card.writer().sync_name("42@v1").unwrap();
    item["name"] = json!("新名");
    assert_eq!(card.item(), item);
    let p = card.f.probe.borrow();
    assert_eq!(p.web_card_reads, 0);
    assert_eq!(p.web_updates, [json!({"id":"CARD","name":"新名"})]);
}

#[test]
fn missing_historical_plans_allow_reads_and_name_only_repair() {
    let card = name_fixture();
    let mut envelope: Value = serde_json::from_slice(&fs::read(&card.index).unwrap()).unwrap();
    let manifest = &mut envelope["payload"]["manifest"];
    manifest.as_object_mut().unwrap().remove("cardPlans");
    manifest["receipts"]["old"] = json!({"requestHash":"a".repeat(64),"planDigest":"b".repeat(64),
        "summary":{"ref":"42@v1"},"cardIds":["CARD"]});
    let payload = envelope["payload"].to_string();
    envelope["sha256"] = json!(sha(payload.as_bytes()));
    fs::write(&card.index, envelope.to_string()).unwrap();
    assert_eq!(card.writer().current().unwrap().records.len(), 2);
    let index = fs::read(&card.index).unwrap();
    card.writer().sync_name("42@v1").unwrap();
    assert_eq!(card.item()["name"], "新名");
    assert_eq!(fs::read(&card.index).unwrap(), index);
    assert_eq!(card.f.probe.borrow().web_updates.len(), 1);
}

#[test]
fn legacy_display_shapes_do_not_block_business_read_or_unrelated_name_repair() {
    for legacy in [Value::Null, json!("old-format"), json!({})] {
        let card = name_fixture();
        let mut envelope: Value = serde_json::from_slice(&fs::read(&card.index).unwrap()).unwrap();
        let manifest = &mut envelope["payload"]["manifest"];
        manifest["cardPlans"] = legacy;
        manifest["receipts"]["other"] = json!({"requestHash":"a".repeat(64),"planDigest":"b".repeat(64),
            "summary":{"ref":"42@v1"},"cardIds":["OTHER"]});
        let payload = envelope["payload"].to_string();
        envelope["sha256"] = json!(sha(payload.as_bytes()));
        fs::write(&card.index, envelope.to_string()).unwrap();
        assert_eq!(card.writer().current().unwrap().records.len(), 2);
        card.writer().sync_name("42@v1").unwrap();
        assert_eq!(card.item()["name"], "新名");
    }
}

#[test]
fn sync_name_does_not_project_unrelated_untitled_resource() {
    let card = name_fixture();
    let mut envelope: Value = serde_json::from_slice(&fs::read(&card.index).unwrap()).unwrap();
    envelope["payload"]["manifest"]["resources"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"7","versions":[]}));
    let payload = envelope["payload"].to_string();
    envelope["sha256"] = json!(sha(payload.as_bytes()));
    fs::write(&card.index, envelope.to_string()).unwrap();
    card.writer().sync_name("42@v1").unwrap();
    assert_eq!(card.item()["name"], "新名");
}

#[test]
fn sync_name_rejects_duplicate_exact_reference_even_with_different_item_ids() {
    let card = name_fixture();
    let mut envelope: Value = serde_json::from_slice(&fs::read(&card.index).unwrap()).unwrap();
    let versions = envelope["payload"]["manifest"]["resources"][0]["versions"]
        .as_array_mut()
        .unwrap();
    let mut duplicate = versions[0].clone();
    duplicate["file"]["objectId"] = json!("OTHER");
    versions.push(duplicate);
    let payload = envelope["payload"].to_string();
    envelope["sha256"] = json!(sha(payload.as_bytes()));
    fs::write(&card.index, envelope.to_string()).unwrap();
    assert!(
        card.writer()
            .sync_name("42@v1")
            .unwrap_err()
            .contains("AMBIGUOUS_REFERENCE")
    );
    assert!(card.f.probe.borrow().web_updates.is_empty());
}

#[test]
fn sync_name_ignores_unrelated_legacy_receipt_without_display_fields() {
    let card = name_fixture();
    let mut envelope: Value = serde_json::from_slice(&fs::read(&card.index).unwrap()).unwrap();
    let manifest = &mut envelope["payload"]["manifest"];
    manifest["resources"].as_array_mut().unwrap().push(json!({"id":"7","lineageId":"7","title":"other","versions":[{"id":"v1","snapshot":{"title":"other"}}]}));
    manifest["receipts"]["old"] =
        json!({"requestHash":"a".repeat(64),"planDigest":"b".repeat(64),"summary":{"ref":"7@v1"}});
    let payload = envelope["payload"].to_string();
    envelope["sha256"] = json!(sha(payload.as_bytes()));
    fs::write(&card.index, envelope.to_string()).unwrap();
    card.writer().sync_name("42@v1").unwrap();
    assert_eq!(card.item()["name"], "新名");
}
