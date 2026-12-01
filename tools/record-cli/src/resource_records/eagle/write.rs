//! Plan, commit, and observe Eagle mutations. Only commit writes to Eagle.
mod edit;
mod object;
mod observation;

use self::edit::{display, exact_file, pack_targets, planning, storage_ref};
use super::{
    index::Loaded,
    projection::{canonical_ref, files, project_manifest, required, resources},
    *,
};
use crate::resource_records::batch::{ItemStatus, Observation, Operation, Source, WriteAdapter};
use crate::resource_records::projection::ExactRef;
use serde::Serialize;

pub(super) const PENDING_OBJECT: &str = "RR-PENDING-OBJECT";

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Plan {
    library_id: String,
    revision: String,
    after: String,
    unchanged: bool,
    source_sha256: Option<String>,
    registration: Option<Registration>,
    request_hash: String,
    plan_digest: String,
    replayed: bool,
    summary: Value,
    cards: std::collections::BTreeMap<String, Value>,
}

pub(super) struct FixedAttempt {
    plan: Plan,
    next: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Registration {
    reference: String,
    key: String,
    sha256: String,
    source: PathBuf,
    filename: String,
    fresh: bool,
    reuse: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    request_hash: Option<String>,
}

impl Registration {
    fn imports(&self) -> bool {
        self.fresh && self.reuse.is_none()
    }
}

struct Draft {
    manifest: Value,
    registration: Option<Registration>,
}

impl WriteAdapter for Eagle {
    fn library_id(&self) -> &str {
        &self.library_id
    }

    fn capability(&self, operation: &Operation) -> Result<(), String> {
        if registered_tags(operation).iter().any(|tag| {
            [OBJECT_TAG, RECORD_TAG, HEAD_TAG, REVISION_TAG]
                .iter()
                .any(|known| tag.eq_ignore_ascii_case(known))
                || index::reserved_slot_tag(tag)
                || tag.to_ascii_lowercase().starts_with("rr-fixed-trial-seed-")
                || object::is_registration_tag(tag)
        }) {
            return Err("Eagle UNSUPPORTED: registration uses a reserved storage tag".into());
        }
        Ok(())
    }

    fn prepare(&mut self, operation: &Operation, source: Option<&Source>) -> Result<Value, String> {
        planning::make_plan(self, operation, source, true)
    }

    fn preview(&mut self, operation: &Operation, source: Option<&Source>) -> Result<Value, String> {
        planning::make_plan(self, operation, source, false)
    }

    fn commit(&mut self, operation: &Operation, value: &Value) -> Result<(), String> {
        self.fixed_attempt = None;
        let plan = self.decode_plan(operation, value)?;
        self.capability(operation)?;
        let loaded = self.load()?;
        let receipt = plan.current_receipt(&loaded, operation)?;
        if let Some(receipt) = receipt {
            return self.replay_commit(&loaded, receipt, &plan);
        }
        plan.require_unpublished(&loaded.revision)?;
        self.preflight_publication(&plan.revision)?;
        let draft = edit::Target::restore(self, &loaded, operation, &plan)?;
        if plan.unchanged {
            return display::sync(self, &loaded.manifest, plan.cards.keys(), &loaded.revision);
        }
        self.commit_draft(operation, plan, draft, &loaded)
    }

    fn read_back(&mut self, operation: &Operation, value: &Value) -> Observation {
        match self.observe(operation, value) {
            Ok(observation) => observation,
            Err(reason) => Observation {
                status: ItemStatus::Unknown,
                reason: Some(reason),
                evidence: None,
            },
        }
    }
    fn observe_commit(
        &mut self,
        operation: &Operation,
        value: &Value,
        commit: &Result<(), String>,
    ) -> Observation {
        let mut observed = self.read_back(operation, value);
        self.fixed_attempt = None;
        if observed.status == ItemStatus::Unknown
            && let Err(reason) = commit
            && reason.starts_with("Eagle WRITE_NOT_APPLIED:")
            && let Ok(plan) = self.decode_plan(operation, value)
            && !plan
                .registration
                .as_ref()
                .is_some_and(Registration::imports)
            && observed
                .evidence
                .as_ref()
                .is_some_and(|e| e["revision"] == plan.revision)
        {
            observed.status = ItemStatus::NotApplied;
            observed.reason = Some(reason.clone());
        }
        observed
    }
}

impl Eagle {
    pub(in crate::resource_records) fn sync_name(&self, reference: &str) -> Result<Value, String> {
        let loaded = self.load()?;
        let (item_id, title) = display::name_target(&loaded.manifest, reference)?;
        self.rename_bound_card(&item_id, &title)?;
        Ok(json!({"ref":reference,"itemId":item_id,"name":title}))
    }
    fn replay_commit(&self, loaded: &Loaded, receipt: &Value, plan: &Plan) -> Result<(), String> {
        if receipt["planDigest"] != plan.plan_digest {
            return Err(
                "Eagle STALE_PLAN: authorized digest differs from published receipt".into(),
            );
        }
        self.project(loaded)?;
        let plans = planning::receipt_plans(&loaded.manifest, receipt)?;
        // A later publication can rebind the same card ID to a new plan.
        // Its POST is not authorized by this receipt. Old receipts without
        // the binding also fall back to independent observation only.
        if receipt["cardPlanDigest"] != digest_value(&plans)? {
            return Ok(());
        }
        self.preflight_publication(&loaded.revision)?;
        display::sync(self, &loaded.manifest, plans.keys(), &loaded.revision)
    }

    fn commit_draft(
        &mut self,
        operation: &Operation,
        plan: Plan,
        mut draft: Draft,
        loaded: &Loaded,
    ) -> Result<(), String> {
        let (prior, cards) = self.stage_original(loaded, operation, &plan, &mut draft)?;
        planning::install(&mut draft.manifest, operation, &plan, &cards)?;
        let mut offered = None;
        let result = self.publish(&prior, &draft.manifest, &mut offered);
        self.fixed_attempt = offered.clone().map(|next| FixedAttempt { plan, next });
        result?;
        let revision =
            offered.ok_or("Eagle WRITE_OUTCOME_UNKNOWN: no offered fixed index revision")?;
        display::sync(self, &draft.manifest, cards.keys(), &revision)
    }

    fn stage_original(
        &self,
        loaded: &Loaded,
        operation: &Operation,
        plan: &Plan,
        draft: &mut Draft,
    ) -> Result<(String, display::Plans), String> {
        Ok(match draft.registration.as_ref() {
            Some(reg) if reg.imports() => {
                self.verified_registration_source(reg)?;
                let prior = edit::intent::before_add(self, loaded, operation, plan, reg)?;
                let id = self.import_object(operation, &prior, reg)?;
                let cards = self.bind_imported_cards(
                    loaded,
                    &mut draft.manifest,
                    (&reg.reference, &id),
                    plan,
                )?;
                (prior, cards)
            }
            reg => {
                if let Some(reg) = reg.filter(|reg| reg.reuse.is_some()) {
                    self.verified_registration_source(reg)?;
                }
                (plan.revision.clone(), plan.cards.clone())
            }
        })
    }

    fn bind_imported_cards(
        &self,
        loaded: &Loaded,
        manifest: &mut Value,
        binding: (&str, &str),
        plan: &Plan,
    ) -> Result<display::Plans, String> {
        let (reference, id) = binding;
        if id == PENDING_OBJECT || self.fixed_index_id.as_deref() == Some(id) {
            return Err("Eagle OBJECT_CONFLICT: Add returned a reserved item ID".into());
        }
        edit::set_object_id(manifest, reference, id)?;
        let base = edit::baseline(&loaded.manifest)?;
        let cards = display::plan(self, &base, manifest, plan.summary["ref"].as_str())?;
        if plan
            .cards
            .iter()
            .any(|(key, expected)| key != PENDING_OBJECT && cards.get(key) != Some(expected))
        {
            return Err(
                "Eagle STALE_PLAN: another bound card changed while importing the original".into(),
            );
        }

        Ok(cards)
    }

    fn prepare_registration(
        &self,
        loaded: &Loaded,
        operation: &Operation,
        reg: &mut Registration,
        manifest: &mut Value,
    ) -> Result<(), String> {
        if let Some(id) = edit::receipt_key(operation) {
            reg.key = format!(
                "resource-next:request:v2:{}",
                sha(json!([self.library_id, id]).to_string().as_bytes())
            );
            reg.request_hash = Some(planning::request_hash(operation, Some(&reg.sha256))?);
            edit::set_key(manifest, &reg.reference, &reg.key)?;
        }
        self.bind_registration(&loaded.manifest, operation, reg)?;
        if let Some(id) = &reg.reuse {
            edit::set_object_id(manifest, &reg.reference, id)?;
        }
        Ok(())
    }

    fn verify_version_bindings(&self, manifest: &Value, focus: &str) -> Result<(), String> {
        let v = edit::version(manifest, &ExactRef::parse(focus)?)?;
        if v.get("pack").is_some() {
            self.verify_pack_targets(manifest, focus)?;
        }
        for file in v
            .get("file")
            .into_iter()
            .chain(projection::array(v, "members"))
        {
            if file["objectId"] != PENDING_OBJECT {
                self.verify_file_binding(file)?;
            }
        }
        Ok(())
    }

    fn bind_registration(
        &self,
        manifest: &Value,
        operation: &Operation,
        reg: &mut Registration,
    ) -> Result<(), String> {
        if !reg.fresh {
            return self.verify_registered(manifest, operation, reg).map(|_| ());
        }
        let reuse = self.reusable_object(reg, registered_tags(operation))?;
        let locator = reuse.as_deref().unwrap_or(PENDING_OBJECT);
        if resources(manifest)?
            .iter()
            .flat_map(files)
            .any(|file| file["objectId"] == locator)
        {
            return Err("Eagle OBJECT_CONFLICT: registration locator is already indexed".into());
        }
        reg.reuse = reuse;
        Ok(())
    }

    fn decode_plan(&self, operation: &Operation, value: &Value) -> Result<Plan, String> {
        let plan = Plan::deserialize(value).map_err(|_| "Eagle INVALID_PLAN: malformed plan")?;
        if plan.library_id != self.library_id
            || ![
                &plan.revision,
                &plan.after,
                &plan.plan_digest,
                &plan.request_hash,
            ]
            .into_iter()
            .chain(plan.source_sha256.as_ref())
            .all(|digest| valid_hash(digest))
            || plan.request_hash
                != planning::request_hash(operation, plan.source_sha256.as_deref())?
            || plan
                .registration
                .as_ref()
                .is_some_and(|reg| Some(&reg.sha256) != plan.source_sha256.as_ref())
        {
            return Err("Eagle INVALID_PLAN: mismatched binding or operation".into());
        }
        Ok(plan)
    }

    fn verify_pack(&self, manifest: &Value, op: &Operation) -> Result<(), String> {
        let Operation::PackCreate { reference, .. } = op else {
            return Ok(());
        };
        self.verify_pack_targets(manifest, reference)
    }

    fn verify_file_binding(&self, file: &Value) -> Result<(), String> {
        self.verified_object(required(file, "objectId")?, required(file, "sha256")?)
            .map(|_| ())
    }

    fn verify_pack_targets(&self, manifest: &Value, reference: &str) -> Result<(), String> {
        for file in pack_targets(manifest, reference)? {
            self.verify_file_binding(file)?;
        }
        Ok(())
    }
}

fn registered_tags(op: &Operation) -> &[String] {
    match op {
        Operation::Register { metadata, .. }
        | Operation::RegisterAuto { metadata, .. }
        | Operation::Successor { set: metadata, .. } => metadata.tags.as_deref().unwrap_or(&[]),
        _ => &[],
    }
}

fn digest_value(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_vec(value)
        .map(|bytes| sha(&bytes))
        .map_err(|e| format!("Eagle fingerprint encoding: {e}"))
}

impl Plan {
    fn current_receipt<'a>(
        &self,
        loaded: &'a Loaded,
        operation: &Operation,
    ) -> Result<Option<&'a Value>, String> {
        if !self.replayed
            && edit::receipt_key(operation).is_none()
            && loaded.revision != self.revision
        {
            return Err("Eagle STALE_INDEX: library changed after planning".into());
        }
        planning::receipt(&loaded.manifest, operation, &self.request_hash)
    }

    fn require_unpublished(&self, revision: &str) -> Result<(), String> {
        if self.replayed {
            return Err("Eagle STALE_PLAN: receipt disappeared".into());
        }
        if revision != self.revision {
            return Err("Eagle STALE_INDEX: library changed after planning".into());
        }
        Ok(())
    }
}
