//! Plan, commit, and observe Eagle mutations. Only commit writes to Eagle.
mod edit;
mod local_batch;
pub(in crate::resource_records) mod local_index;
mod object;
mod observation;
pub(in crate::resource_records) mod replica;
pub(super) use edit::baseline as migration_baseline;
pub(in crate::resource_records) use local_batch::{apply_local, preview_local};

use self::edit::{display, exact_file, pack_targets, planning, storage_ref};
use super::{
    index::Loaded,
    projection::{canonical_ref, files, project_manifest, required, resources},
    *,
};
use crate::resource_records::batch::{
    CommitError, ItemStatus, Observation, Operation, PrepareError, Source, WriteAdapter,
};
use crate::resource_records::projection::ExactRef;
use serde::Serialize;

pub(super) const PENDING_OBJECT: &str = "RR-PENDING-OBJECT";

#[derive(Clone, Debug, PartialEq)]
pub(in crate::resource_records) struct Plan {
    library_id: String,
    revision: String,
    after: String,
    unchanged: bool,
    source_sha256: Option<String>,
    registration: Option<Registration>,
    request_hash: String,
    plan_digest: String,
    replayed: bool,
    summary: planning::Summary,
    cards: std::collections::BTreeMap<String, Value>,
}

pub(super) struct FixedAttempt {
    plan: Plan,
    next: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Registration {
    reference: String,
    key: String,
    sha256: String,
    source: PathBuf,
    filename: String,
    fresh: bool,
    reuse: Option<String>,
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
    type Plan = Plan;

    fn library_id(&self) -> &str {
        &self.library_id
    }

    fn capability(&self, operation: &Operation) -> Result<(), String> {
        validate_registration_tags(operation)
    }

    fn prepare(
        &mut self,
        operation: &Operation,
        source: Option<&Source>,
    ) -> Result<Plan, PrepareError> {
        planning::make_plan(self, operation, source, true)
    }

    fn preview(
        &mut self,
        operation: &Operation,
        source: Option<&Source>,
    ) -> Result<Plan, PrepareError> {
        planning::make_plan(self, operation, source, false)
    }

    fn preview_fields<'a>(&self, plan: &'a Plan) -> Result<(&'a str, bool, Value), String> {
        plan.preview_fields()
    }

    fn commit(&mut self, operation: &Operation, plan: &Plan) -> Result<(), CommitError> {
        self.fixed_attempt = None;
        plan.validate(self, operation)?;
        let plan = plan.clone();
        self.capability(operation)?;
        let loaded = self.load()?;
        let receipt = plan.current_receipt(&loaded, operation)?;
        if let Some(receipt) = receipt {
            return self
                .replay_commit(&loaded, receipt, &plan)
                .map_err(Into::into);
        }
        plan.require_unpublished(&loaded.revision)?;
        self.preflight_publication(&plan.revision)?;
        let draft = edit::Target::restore(self, &loaded, operation, &plan)?;
        if plan.unchanged {
            return display::sync(self, &loaded.manifest, plan.cards.keys(), &loaded.revision)
                .map_err(Into::into);
        }
        self.commit_draft(operation, plan, draft, &loaded)
    }

    fn read_back(&mut self, operation: &Operation, plan: &Plan) -> Observation {
        if let Err(reason) = plan.validate(self, operation) {
            return Observation {
                status: ItemStatus::Unknown,
                reason: Some(reason),
                evidence: None,
            };
        }
        match self.observe(operation, plan) {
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
        plan: &Plan,
        commit: &Result<(), CommitError>,
    ) -> Observation {
        let mut observed = self.read_back(operation, plan);
        self.fixed_attempt = None;
        if observed.status == ItemStatus::Unknown
            && let Err(CommitError::NotApplied(reason)) = commit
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
    ) -> Result<(), CommitError> {
        let (prior, cards) = self.stage_original(loaded, operation, &plan, &mut draft)?;
        planning::install(&mut draft.manifest, operation, &plan, &cards)?;
        let mut offered = None;
        let result = self.publish(&prior, &draft.manifest, &mut offered);
        self.fixed_attempt = offered.clone().map(|next| FixedAttempt { plan, next });
        result?;
        let revision =
            offered.ok_or("Eagle WRITE_OUTCOME_UNKNOWN: no offered fixed index revision")?;
        display::sync(self, &draft.manifest, cards.keys(), &revision).map_err(Into::into)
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
        let cards = display::plan(self, &loaded.manifest, manifest, plan.summary.reference())?;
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
}

fn validate_registration_tags(operation: &Operation) -> Result<(), String> {
    if registered_tags(operation).iter().any(|tag| {
        [OBJECT_TAG, RECORD_TAG, HEAD_TAG, REVISION_TAG]
            .iter()
            .any(|known| tag.eq_ignore_ascii_case(known))
            || index::reserved_slot_tag(tag)
            || tag.to_ascii_lowercase().starts_with("rr-fixed-trial-seed-")
            || is_registration_tag(tag)
    }) {
        return Err("Eagle UNSUPPORTED: registration uses a reserved storage tag".into());
    }
    Ok(())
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
    fn validate(&self, eagle: &Eagle, operation: &Operation) -> Result<(), String> {
        if self.library_id != eagle.library_id
            || ![
                &self.revision,
                &self.after,
                &self.plan_digest,
                &self.request_hash,
            ]
            .into_iter()
            .chain(self.source_sha256.as_ref())
            .all(|digest| valid_hash(digest))
            || self.request_hash
                != planning::request_hash(operation, self.source_sha256.as_deref())?
            || self
                .registration
                .as_ref()
                .is_some_and(|reg| Some(&reg.sha256) != self.source_sha256.as_ref())
        {
            return Err("Eagle INVALID_PLAN: mismatched binding or operation".into());
        }
        Ok(())
    }

    pub(in crate::resource_records) fn preview_fields(
        &self,
    ) -> Result<(&str, bool, Value), String> {
        Ok((
            &self.plan_digest,
            self.replayed,
            self.summary.output.clone(),
        ))
    }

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
