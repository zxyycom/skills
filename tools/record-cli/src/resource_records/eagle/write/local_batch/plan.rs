mod body;
mod media;

use super::{BatchInput, Claims, Failure};
use crate::resource_records::{
    batch::{Operation, Source},
    eagle::write::{
        Draft, Registration, digest_value, edit,
        local_index::{LocalIndex, LocalSnapshot},
        object::indexed_filename,
        project_manifest, validate_registration_tags,
    },
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) struct Candidate {
    pub(super) manifest: Value,
    pub(super) steps: Vec<Step>,
}

#[derive(Clone, Copy)]
struct StepInput<'a> {
    index: &'a LocalIndex,
    revision: &'a str,
    op: &'a Operation,
    source: Option<&'a Source>,
    claims: &'a Claims,
    position: usize,
}

impl StepInput<'_> {
    fn summarize(
        &self,
        target: &edit::Target<'_>,
        manifest: &Value,
        hash: &str,
    ) -> Result<(Value, String), String> {
        let summary = edit::planning::summary(
            target.base,
            manifest,
            self.op,
            target.focus.as_deref(),
            &Default::default(),
        )?
        .output;
        let digest = digest_value(&json!([
            self.index.library_id(),
            self.revision,
            hash,
            summary,
            self.source.and_then(|s| s.path.file_name())
        ]))?;
        Ok((summary, digest))
    }

    fn request_key(&self) -> Result<Option<String>, String> {
        edit::receipt_key(self.op)
            .map(|id| {
                digest_value(&json!([self.index.library_id(), id]))
                    .map(|digest| format!("resource-next:request:v2:{digest}"))
            })
            .transpose()
    }

    fn bind_registration(&self, base: &Value, draft: &mut Draft, hash: &str) -> Result<(), String> {
        let key = self.request_key()?;
        let Some(reg) = draft.registration.as_mut() else {
            return key.map_or(Ok(()), |key| {
                super::claims::check_no_other_claim(self.index, &key)
            });
        };
        if let Some(key) = key {
            reg.key = key;
            reg.request_hash = Some(hash.to_owned());
            edit::set_key(&mut draft.manifest, &reg.reference, &reg.key)?;
        }
        if let Some(id) = self.claims.item(self.position, reg)? {
            bind_import(base, &mut draft.manifest, reg, id)
        } else if reg.fresh {
            let temporary = format!("RR-UNBOUND-{}", digest_value(&reg.key)?);
            edit::set_object_id(&mut draft.manifest, &reg.reference, &temporary)
        } else {
            Ok(())
        }
    }

    fn record_receipt(&self, manifest: &mut Value, mut receipt: Value, focus: Option<&str>) {
        if let Some(id) = edit::receipt_key(self.op) {
            if let Some(evidence) = self.claims.committed_import(self.position) {
                receipt["import"] = evidence;
            }
            manifest["receipts"][id] = receipt;
        } else if matches!(self.op, Operation::MetadataUpdateRef { .. })
            && let Some(focus) = focus
        {
            manifest["corrections"][focus] = receipt;
        }
    }
}

fn validate_candidate(
    candidate: &Candidate,
    index: &LocalIndex,
    base: &LocalSnapshot,
) -> Result<(), Failure> {
    let manifest = &candidate.manifest;
    project_manifest(manifest, index.library_id(), &base.projection.revision)
        .map_err(Failure::batch)?;
    super::super::index::validate_manifest(manifest).map_err(Failure::batch)?;
    let size = serde_json::to_vec_pretty(manifest)
        .map_err(|e| Failure::batch(e.to_string()))?
        .len() as u64;
    if size + 4096 > crate::resource_records::eagle::index::MAX_INDEX {
        return Err(Failure::batch(
            "Eagle INDEX_CAPACITY: candidate local JSON exceeds safe size".into(),
        ));
    }
    Ok(())
}

fn bind_import(
    base: &Value,
    manifest: &mut Value,
    reg: &Registration,
    id: &str,
) -> Result<(), String> {
    use crate::resource_records::eagle::projection::{files, resources};
    if resources(base)?
        .iter()
        .flat_map(files)
        .any(|file| file["objectId"] == id)
    {
        return Err("Eagle OBJECT_CONFLICT: imported item is already indexed".into());
    }
    edit::set_object_id(manifest, &reg.reference, id)
}

pub(super) struct Step {
    pub(super) summary: Value,
    pub(super) plan_digest: String,
    pub(super) replayed: bool,
    pub(super) focus: Option<String>,
    pub(super) import: Option<Registration>,
    pub(super) indexed: Option<IndexedRegistration>,
    pub(super) old_pending: bool,
    pub(super) media_facts: Vec<(String, String)>,
    pub(super) replayed_import: Option<Value>,
}

#[derive(PartialEq)]
pub(super) struct IndexedRegistration {
    pub(super) id: String,
    pub(super) filename: Option<String>,
    pub(super) registration: Registration,
}

impl IndexedRegistration {
    fn from_draft(base: &Value, draft: &Draft) -> Result<Option<Self>, String> {
        let Some(registration) = draft.registration.as_ref().filter(|reg| !reg.fresh) else {
            return Ok(None);
        };
        let file = edit::exact_file(base, &registration.reference)?;
        if file["registrationKey"] != registration.key || file["sha256"] != registration.sha256 {
            return Err("Eagle OBJECT_CONFLICT: manifest registration identity".into());
        }
        let id = super::super::required(file, "objectId")?.to_owned();
        let filename = indexed_filename(base, file)?;
        if filename.is_some_and(|name| name != registration.filename) {
            return Err(
                "Eagle OBJECT_CONFLICT: source filename differs from the existing binding".into(),
            );
        }
        Ok(Some(Self {
            id,
            filename: filename.map(str::to_owned),
            registration: registration.clone(),
        }))
    }
}

impl Candidate {
    pub(super) fn build(
        input: &BatchInput<'_>,
        base: &LocalSnapshot,
        claims: &Claims,
        enforce_body: bool,
    ) -> Result<Self, Failure> {
        let mut result = Self {
            manifest: base.manifest.clone(),
            steps: vec![],
        };
        for (i, op) in input.operations.iter().enumerate() {
            let step = result
                .step(StepInput {
                    index: input.index,
                    revision: &base.projection.revision,
                    op,
                    source: input.sources.get(i),
                    claims,
                    position: i,
                })
                .map_err(|reason| Failure {
                    position: i,
                    reason,
                })?;
            result.steps.push(step);
        }
        if enforce_body {
            result
                .check_body(&base.manifest, input.operations)
                .map_err(Failure::batch)?;
        }
        validate_candidate(&result, input.index, base)?;
        Ok(result)
    }

    fn step(&mut self, input: StepInput<'_>) -> Result<Step, String> {
        let StepInput { op, source, .. } = input;
        validate_registration_tags(op)?;
        let semantic_hash = edit::planning::request_hash(op, source.map(|s| s.sha256.as_str()))?;
        if let Some(receipt) = edit::planning::receipt(&self.manifest, op, &semantic_hash)? {
            return replay(receipt, source);
        }
        self.apply_new_step(input, &semantic_hash)
    }

    fn apply_new_step(
        &mut self,
        input: StepInput<'_>,
        semantic_hash: &str,
    ) -> Result<Step, String> {
        let StepInput { op, source, .. } = input;
        let target = edit::Target::from_manifest(&self.manifest, op)?;
        let mut draft = target.edit(source.map(|s| (s.path.as_path(), s.sha256.as_str())))?;
        let old_pending =
            edit::intent::check(target.base, op, semantic_hash, target.focus.as_deref())
                .map_err(|e| e.to_string())?
                .is_some();
        input.bind_registration(target.base, &mut draft, semantic_hash)?;
        let (summary, plan_digest) = input.summarize(&target, &draft.manifest, semantic_hash)?;
        let indexed = IndexedRegistration::from_draft(target.base, &draft)?;
        let import = draft.registration.filter(|reg| reg.fresh);
        let media_facts = self
            .step_media(
                &draft.manifest,
                op,
                target.focus.as_deref(),
                import.as_ref(),
            )?
            .into_iter()
            .filter(|(id, _)| !indexed.as_ref().is_some_and(|binding| binding.id == *id))
            .collect::<Vec<_>>();
        let receipt = json!({"requestHash":semantic_hash,"planDigest":plan_digest,"summary":summary,"cardIds":[]});
        input.record_receipt(&mut draft.manifest, receipt, target.focus.as_deref());
        edit::intent::clear(&mut draft.manifest, op);
        let step = Step {
            summary,
            plan_digest,
            replayed: false,
            focus: target.focus,
            import,
            indexed,
            old_pending,
            media_facts,
            replayed_import: None,
        };
        self.manifest = draft.manifest;
        Ok(step)
    }

    fn step_media<'a>(
        &'a self,
        manifest: &Value,
        op: &Operation,
        focus: Option<&str>,
        import: Option<&'a Registration>,
    ) -> Result<Vec<(String, String)>, String> {
        if !matches!(
            op,
            Operation::PackCreate { .. } | Operation::Successor { .. } | Operation::Register { .. }
        ) {
            return Ok(vec![]);
        }
        let planned_imports = self
            .steps
            .iter()
            .filter_map(|step| step.import.as_ref())
            .chain(import)
            .map(|reg| reg.key.as_str())
            .collect::<BTreeSet<_>>();
        media::media_facts(manifest, op, focus, &planned_imports)
    }

    pub(super) fn check_expected(&self, expected: Option<&str>) -> Result<(), String> {
        if expected.is_some_and(|digest| self.steps[0].plan_digest != digest) {
            return Err("plan digest changed; run batch --preview again before applying".into());
        }
        Ok(())
    }

    pub(super) fn needs_media(&self) -> bool {
        self.steps.iter().any(|step| {
            step.import.is_some() || step.indexed.is_some() || !step.media_facts.is_empty()
        })
    }

    pub(super) fn check_media_facts(&self, before: &[Step]) -> Result<(), String> {
        if before.iter().zip(&self.steps).any(|(before, after)| {
            before.media_facts != after.media_facts || before.indexed != after.indexed
        }) {
            return Err("Eagle STALE_INDEX: media bindings changed outside the edit lock".into());
        }
        Ok(())
    }
}

fn replay(receipt: &Value, source: Option<&Source>) -> Result<Step, String> {
    if let Some(source) = source
        && receipt["import"].is_object()
        && receipt["import"]["filename"].as_str()
            != source.path.file_name().and_then(|n| n.to_str())
    {
        return Err(
            "Eagle REQUEST_CONFLICT: source filename differs from the committed receipt".into(),
        );
    }
    Ok(Step {
        summary: receipt["summary"].clone(),
        plan_digest: receipt["planDigest"]
            .as_str()
            .expect("validated receipt")
            .into(),
        replayed: true,
        focus: None,
        import: None,
        indexed: None,
        old_pending: false,
        media_facts: vec![],
        replayed_import: receipt.get("import").cloned(),
    })
}
