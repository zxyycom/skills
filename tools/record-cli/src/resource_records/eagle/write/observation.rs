//! Reconcile an attempted publication against the current envelope, originals and display cards.
use super::*;

impl Eagle {
    pub(super) fn observe(
        &self,
        operation: &Operation,
        value: &Value,
    ) -> Result<Observation, String> {
        let plan = self.decode_plan(operation, value)?;
        let mut loaded = self.load()?;
        let mut evidence =
            json!({"libraryId":self.library_id,"revision":loaded.revision,"itemId":loaded.item_id});
        if let Some(receipt) = planning::receipt(&loaded.manifest, operation, &plan.request_hash)? {
            return self.observe_receipt(&loaded, &plan, receipt, evidence);
        }
        if let Some(reg) = &plan.registration {
            self.observe_registration(&mut loaded.manifest, operation, reg, &mut evidence)?;
        }
        self.settle_observation(operation, &plan, &loaded, evidence)
    }

    fn observe_receipt(
        &self,
        loaded: &Loaded,
        plan: &Plan,
        receipt: &Value,
        mut evidence: Value,
    ) -> Result<Observation, String> {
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
        let cards = planning::receipt_plans(&loaded.manifest, receipt)?;
        if receipt["planDigest"] != plan.plan_digest {
            return Err("Eagle STALE_PLAN: observed a different authorized publication".into());
        }
        self.verify_version_bindings(&loaded.manifest, required(&receipt["summary"], "ref")?)?;
        evidence["result"] = receipt["summary"].clone();
        self.display_observation(loaded, evidence, cards.values())
    }

    fn settle_observation(
        &self,
        operation: &Operation,
        plan: &Plan,
        loaded: &Loaded,
        evidence: Value,
    ) -> Result<Observation, String> {
        if self.exact_fixed_result(plan, &loaded.revision)
            && (self.fixed_index_id.is_some() || digest_value(&loaded.manifest)? == plan.after)
        {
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
        if self.fixed_index_id.is_none() {
            return true;
        }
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
        manifest: &mut Value,
        operation: &Operation,
        reg: &Registration,
        evidence: &mut Value,
    ) -> Result<(), String> {
        if edit::find_file(manifest, ExactRef::parse(&reg.reference)?)?.is_some() {
            evidence["object"] = self.verify_registered(manifest, operation, reg)?;
            if self.fixed_index_id.is_none() && reg.imports() {
                edit::set_object_id(manifest, &reg.reference, PENDING_OBJECT)?;
            }
        }
        Ok(())
    }

    fn observe_unpublished(&self, plan: &Plan, mut evidence: Value) -> Result<Observation, String> {
        if let Some(staged) = self.pending_publication(&plan.revision)? {
            evidence["unpublishedIndex"] = json!(staged);
        }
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
