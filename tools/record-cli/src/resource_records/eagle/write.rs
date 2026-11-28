//! Journal-facing mutation and reconciliations. Only commit can write to Eagle.
mod edit;
mod object;

use self::edit::{draft, exact_file, pack_targets, storage_ref};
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
    operation_hash: String,
    registration: Option<Registration>,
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
        match operation {
            Operation::Register { metadata, .. }
                if metadata.tags.iter().flatten().any(|tag| {
                    [OBJECT_TAG, RECORD_TAG, HEAD_TAG, REVISION_TAG]
                        .iter()
                        .any(|known| tag.eq_ignore_ascii_case(known))
                        || super::index::reserved_slot_tag(tag)
                }) =>
            {
                Err("Eagle UNSUPPORTED: registration uses a reserved storage tag".into())
            }
            _ => Ok(()),
        }
    }

    fn prepare(&mut self, operation: &Operation, source: Option<&Source>) -> Result<Value, String> {
        self.capability(operation)?;
        let loaded = self.load()?;
        self.preflight_publication(&loaded.revision)?;
        let edit = self.make_draft(
            &loaded,
            operation,
            source.map(|source| (source.path.as_path(), source.sha256.as_str())),
        )?;
        let plan = Plan {
            library_id: self.library_id.clone(),
            revision: loaded.revision,
            after: digest_value(&edit.manifest)?,
            operation_hash: operation_hash(operation)?,
            registration: edit.registration,
        };
        serde_json::to_value(plan).map_err(|e| format!("Eagle plan encoding: {e}"))
    }

    fn commit(&mut self, operation: &Operation, value: &Value) -> Result<(), String> {
        let plan = self.decode_plan(operation, value)?;
        self.capability(operation)?;
        let loaded = self.load()?;
        if loaded.revision != plan.revision {
            return Err("Eagle STALE_INDEX: library changed after planning".into());
        }
        self.preflight_publication(&plan.revision)?;
        let draft = self.restore_draft(&loaded, operation, &plan)?;
        if loaded.manifest == draft.manifest {
            return Ok(());
        }
        self.commit_draft(operation, &plan.revision, draft)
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
}

impl Eagle {
    fn restore_draft(
        &self,
        loaded: &Loaded,
        operation: &Operation,
        plan: &Plan,
    ) -> Result<Draft, String> {
        let source = plan
            .registration
            .as_ref()
            .map(|reg| (reg.source.as_path(), reg.sha256.as_str()));
        let draft = self.make_draft(loaded, operation, source)?;
        if draft.registration != plan.registration || digest_value(&draft.manifest)? != plan.after {
            return Err("Eagle STALE_PLAN: operation facts changed".into());
        }
        Ok(draft)
    }

    fn commit_draft(
        &self,
        operation: &Operation,
        revision: &str,
        mut draft: Draft,
    ) -> Result<(), String> {
        if let Some(reg) = draft.registration.filter(|reg| reg.fresh) {
            let id = self.import_object(operation, revision, &reg)?;
            edit::set_object_id(&mut draft.manifest, &reg.reference, &id)?;
        }
        self.publish(revision, &draft.manifest)
    }

    fn make_draft(
        &self,
        loaded: &Loaded,
        operation: &Operation,
        source: Option<(&Path, &str)>,
    ) -> Result<Draft, String> {
        self.project(loaded)?;
        let edit = draft(&loaded.manifest, operation, source)?;
        project_manifest(&edit.manifest, &self.library_id, &loaded.revision)?;
        if let Some(reg) = &edit.registration {
            self.check_registration(&loaded.manifest, operation, reg)?;
        }
        self.verify_pack(&edit.manifest, operation)?;
        Ok(edit)
    }

    fn check_registration(
        &self,
        manifest: &Value,
        operation: &Operation,
        reg: &Registration,
    ) -> Result<(), String> {
        if !reg.fresh {
            return self.verify_registered(manifest, operation, reg).map(|_| ());
        }
        if !self.find_objects(reg)?.is_empty() {
            return Err(
                "Eagle ORPHAN_OR_REF_CONFLICT: reconcile unreferenced object before registering"
                    .into(),
            );
        }
        if resources(manifest)?
            .iter()
            .flat_map(files)
            .any(|f| f["objectId"] == PENDING_OBJECT)
        {
            return Err("Eagle INVALID_OBJECT: reserved planning locator is already in use".into());
        }
        Ok(())
    }

    fn decode_plan(&self, operation: &Operation, value: &Value) -> Result<Plan, String> {
        let plan: Plan = serde_json::from_value(value.clone())
            .map_err(|_| "Eagle INVALID_PLAN: malformed plan")?;
        if plan.library_id != self.library_id
            || !valid_hash(&plan.revision)
            || !valid_hash(&plan.after)
            || plan.operation_hash != operation_hash(operation)?
        {
            return Err("Eagle INVALID_PLAN: mismatched binding or operation".into());
        }
        Ok(plan)
    }

    fn observe(&self, operation: &Operation, value: &Value) -> Result<Observation, String> {
        let plan = self.decode_plan(operation, value)?;
        let mut loaded = self.load()?;
        let mut evidence =
            json!({"libraryId":self.library_id,"revision":loaded.revision,"itemId":loaded.item_id});
        if let Some(reg) = &plan.registration {
            self.observe_registration(&mut loaded.manifest, operation, reg, &mut evidence)?;
        }
        if digest_value(&loaded.manifest)? == plan.after {
            self.verify_pack(&loaded.manifest, operation)?;
            self.require_current(&loaded.revision)?;
            return Ok(Observation {
                status: ItemStatus::Applied,
                reason: None,
                evidence: Some(evidence),
            });
        }
        if loaded.revision == plan.revision {
            return self.observe_unpublished(&plan, evidence);
        }
        Ok(Observation {
            status: ItemStatus::Conflict,
            reason: Some("current revision differs from both planned states".into()),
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
            if reg.fresh {
                edit::set_object_id(manifest, &reg.reference, PENDING_OBJECT)?;
            }
        }
        Ok(())
    }

    fn observe_unpublished(&self, plan: &Plan, mut evidence: Value) -> Result<Observation, String> {
        if let Some(staged) = self.pending_publication(&plan.revision)? {
            evidence["unpublishedIndex"] = json!(staged);
        }
        if let Some(reg) = &plan.registration {
            let ids: Vec<_> = self
                .find_objects(reg)?
                .into_iter()
                .map(|(item, _)| item.id)
                .collect();
            if !ids.is_empty() {
                evidence["unpublishedObjectIds"] = json!(ids);
            }
        }
        Ok(Observation {
            status: ItemStatus::Unknown,
            reason: Some("old pointer does not prove no side effect; reconcile staged index/objects before retry".into()),
            evidence: Some(evidence),
        })
    }

    fn verify_pack(&self, manifest: &Value, op: &Operation) -> Result<(), String> {
        let Operation::PackCreate { reference, .. } = op else {
            return Ok(());
        };
        for file in pack_targets(manifest, reference)? {
            self.verified_object(required(file, "objectId")?, required(file, "sha256")?)?;
        }
        Ok(())
    }
}

fn registered_tags(op: &Operation) -> &[String] {
    match op {
        Operation::Register { metadata, .. } => metadata.tags.as_deref().unwrap_or(&[]),
        _ => &[],
    }
}

fn digest_value(value: &Value) -> Result<String, String> {
    serde_json::to_vec(value)
        .map(|bytes| sha(&bytes))
        .map_err(|e| format!("Eagle fingerprint encoding: {e}"))
}

fn operation_hash(operation: &Operation) -> Result<String, String> {
    serde_json::to_vec(operation)
        .map(|bytes| sha(&bytes))
        .map_err(|e| format!("Eagle operation encoding: {e}"))
}
