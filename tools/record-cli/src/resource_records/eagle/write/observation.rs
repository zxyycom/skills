//! Reconcile an attempted publication against the current envelope, originals and display cards.
use super::*;

impl Eagle {
    pub(super) fn observe(
        &self,
        operation: &Operation,
        value: &Value,
    ) -> Result<Observation, String> {
        let plan = self.decode_plan(operation, value)?;
        let loaded = self.load()?;
        if let Some(receipt) = planning::receipt(&loaded.manifest, operation, &plan.request_hash)? {
            return self.observe_receipt(&loaded, operation, &plan, receipt);
        }
        let mut evidence = self.base_evidence(&loaded);
        if let Some(reg) = &plan.registration {
            self.observe_registration(&loaded.manifest, operation, reg, &mut evidence)?;
        }
        self.settle_observation(operation, &plan, &loaded, evidence)
    }

    fn observe_receipt(
        &self,
        loaded: &Loaded,
        operation: &Operation,
        plan: &Plan,
        receipt: &Value,
    ) -> Result<Observation, String> {
        self.check_receipt(loaded, plan, receipt)?;
        let mut evidence = self.base_evidence(loaded);
        evidence["result"] = receipt["summary"].clone();
        let cards = match receipt_cards(&loaded.manifest, receipt) {
            Ok(cards) => cards,
            Err(reason) => {
                self.require_current(&loaded.revision)?;
                evidence["indexPublished"] = json!(true);
                return Ok(Observation {
                    status: ItemStatus::Unknown,
                    reason: Some(format!("Eagle DISPLAY_UNAVAILABLE: {reason}")),
                    evidence: Some(evidence),
                });
            }
        };
        let delegated = later_batch_cards(&loaded.manifest, operation)?;
        let deferred: Vec<_> = cards
            .keys()
            .filter(|id| delegated.contains(*id))
            .cloned()
            .collect();
        if !deferred.is_empty() {
            evidence["displayDelegatedToLaterBatchItem"] = json!(deferred);
        }
        self.display_observation(
            loaded,
            evidence,
            cards
                .iter()
                .filter(|(id, _)| !delegated.contains(*id))
                .map(|(_, card)| card),
        )
    }

    fn base_evidence(&self, loaded: &Loaded) -> Value {
        json!({"libraryId":self.library_id,"revision":loaded.revision,"itemId":loaded.item_id})
    }

    fn check_receipt(&self, loaded: &Loaded, plan: &Plan, receipt: &Value) -> Result<(), String> {
        self.project(loaded)?;
        if self
            .fixed_attempt
            .as_ref()
            .is_some_and(|a| &a.plan == plan && a.next != loaded.revision)
        {
            return Err(
                "Eagle WRITE_OUTCOME_UNKNOWN: published envelope differs from offered bytes".into(),
            );
        }
        if receipt["planDigest"] != plan.plan_digest {
            return Err("Eagle STALE_PLAN: observed a different authorized publication".into());
        }
        self.verify_version_bindings(&loaded.manifest, required(&receipt["summary"], "ref")?)?;
        Ok(())
    }

    fn settle_observation(
        &self,
        operation: &Operation,
        plan: &Plan,
        loaded: &Loaded,
        evidence: Value,
    ) -> Result<Observation, String> {
        if self.exact_fixed_result(plan, &loaded.revision) {
            return self.observe_published(operation, plan, loaded, evidence);
        }
        if loaded.revision == plan.revision
            || edit::receipt_key(operation).is_some_and(|id| {
                loaded.manifest["pendingImports"][id]["requestHash"] == plan.request_hash
            })
        {
            return self.observe_unpublished(plan, evidence);
        }
        Ok(Observation {
            status: ItemStatus::Unknown,
            reason: Some("current revision differs from both planned states".into()),
            evidence: Some(evidence),
        })
    }

    fn observe_published(
        &self,
        operation: &Operation,
        plan: &Plan,
        loaded: &Loaded,
        mut evidence: Value,
    ) -> Result<Observation, String> {
        self.verify_pack(&loaded.manifest, operation)?;
        let mut cards = Vec::new();
        for id in plan.cards.keys() {
            let bound = if id == PENDING_OBJECT {
                required(&evidence["object"], "itemId")?
            } else {
                id
            };
            cards.push(display::stored(&loaded.manifest, bound)?);
        }
        evidence["result"] = plan.summary.clone();
        self.display_observation(loaded, evidence, cards.into_iter())
    }

    fn exact_fixed_result(&self, plan: &Plan, revision: &str) -> bool {
        if plan.unchanged {
            return revision == plan.revision;
        }
        // Compare the outbound envelope, including the actual object ID from Add.
        self.fixed_attempt
            .as_ref()
            .is_some_and(|attempt| &attempt.plan == plan && attempt.next == revision)
    }

    fn display_observation<'a>(
        &self,
        loaded: &Loaded,
        mut evidence: Value,
        cards: impl Iterator<Item = &'a Value>,
    ) -> Result<Observation, String> {
        evidence["indexPublished"] = json!(true);
        for card in cards {
            if let Err(e) = self.verify_card(card) {
                evidence["displayPending"] = card["identity"]["itemId"].clone();
                return Ok(Observation {
                    status: ItemStatus::Unknown,
                    reason: Some(format!("Eagle DISPLAY_PENDING: {e}")),
                    evidence: Some(evidence),
                });
            }
        }
        self.require_current(&loaded.revision)?;
        Ok(Observation {
            status: ItemStatus::Applied,
            reason: None,
            evidence: Some(evidence),
        })
    }

    fn observe_registration(
        &self,
        manifest: &Value,
        operation: &Operation,
        reg: &Registration,
        evidence: &mut Value,
    ) -> Result<(), String> {
        if edit::find_file(manifest, ExactRef::parse(&reg.reference)?)?.is_some() {
            evidence["object"] = self.verify_registered(manifest, operation, reg)?;
        }
        Ok(())
    }

    fn observe_unpublished(&self, plan: &Plan, mut evidence: Value) -> Result<Observation, String> {
        if let Some(reg) = plan.registration.as_ref().filter(|reg| reg.fresh) {
            let ids: Vec<_> = self
                .registration_objects(reg)?
                .into_iter()
                .map(|item| item.id)
                .collect();
            if !ids.is_empty() {
                evidence["unpublishedObjectIds"] = json!(ids);
            }
        }
        Ok(Observation {
            status: ItemStatus::Unknown,
            reason: Some("prior index does not prove absence of side effects; check the library before retry".into()),
            evidence: Some(evidence),
        })
    }
}

fn receipt_cards(
    manifest: &Value,
    receipt: &Value,
) -> Result<std::collections::BTreeMap<String, Value>, String> {
    let cards = planning::receipt_plans(manifest, receipt)?;
    let digest = digest_value(&cards)?;
    if cards.is_empty()
        && (receipt["summary"]["cards"]
            .as_array()
            .is_none_or(|rows| !rows.is_empty())
            || receipt
                .get("cardPlanDigest")
                .is_some_and(|expected| *expected != digest))
    {
        return Err("inconsistent empty display evidence".into());
    }
    Ok(cards)
}

// Only another authenticated receipt from a later position of the same batch
// may take responsibility for a card. Its complete current plan map must match
// its stored digest; a changed aggregate alone proves nothing about any card.
fn later_batch_cards(
    manifest: &Value,
    operation: &Operation,
) -> Result<std::collections::HashSet<String>, String> {
    let mut delegated = std::collections::HashSet::new();
    let Some((prefix, position)) = batch_position(operation) else {
        return Ok(delegated);
    };
    let Some(receipts) = manifest["receipts"].as_object() else {
        return Ok(delegated);
    };
    for (id, receipt) in receipts {
        if !later_position(id, prefix, position) {
            continue;
        }
        let Ok(plans) = planning::receipt_plans(manifest, receipt) else {
            continue;
        };
        if receipt["cardPlanDigest"] == digest_value(&plans)? {
            delegated.extend(plans.into_keys());
        }
    }
    Ok(delegated)
}

fn batch_position(operation: &Operation) -> Option<(&str, usize)> {
    if !matches!(
        operation,
        Operation::RegisterAuto {
            batch_context: Some(_),
            ..
        } | Operation::Successor {
            batch_context: Some(_),
            ..
        }
    ) {
        return None;
    }
    let (prefix, position) = edit::receipt_key(operation)?.rsplit_once(':')?;
    if !prefix.starts_with("batch:") {
        return None;
    }
    Some((prefix, position.parse().ok()?))
}

fn later_position(id: &str, prefix: &str, position: usize) -> bool {
    id.rsplit_once(':')
        .is_some_and(|(other, n)| other == prefix && n.parse::<usize>().is_ok_and(|n| n > position))
}
