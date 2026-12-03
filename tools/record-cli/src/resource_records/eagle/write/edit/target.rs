//! Resolve one operation target on the loaded manifest and plan its verified candidate.
use super::super::{Eagle, Loaded, Plan, PrepareError, digest_value, project_manifest, sha};
use super::*;
use crate::resource_records::eagle::index::decimal_id as number;

/// The pre-edit manifest and the operation's resolved version, when applicable.
pub(in crate::resource_records::eagle::write) struct Target<'a> {
    operation: &'a Operation,
    pub(in crate::resource_records::eagle::write) base: Value,
    pub(in crate::resource_records::eagle::write) focus: Option<String>,
}

impl<'a> Target<'a> {
    pub(in crate::resource_records::eagle::write) fn restore(
        eagle: &Eagle,
        loaded: &Loaded,
        operation: &'a Operation,
        plan: &Plan,
    ) -> Result<Draft, String> {
        let source = plan
            .registration
            .as_ref()
            .map(|reg| (reg.source.as_path(), reg.sha256.as_str()));
        eagle.project(loaded)?;
        let target = Self::from_manifest(&loaded.manifest, operation)?;
        let (draft, observed) = target
            .plan(eagle, loaded, source, false)
            .map_err(|e| e.to_string())?;
        if draft.registration != plan.registration
            || digest_value(&draft.manifest)? != plan.after
            || observed != plan.cards
        {
            return Err("Eagle STALE_PLAN: operation facts changed".into());
        }
        Ok(draft)
    }

    pub(in crate::resource_records::eagle::write) fn from_manifest(
        raw: &Value,
        operation: &'a Operation,
    ) -> Result<Self, String> {
        let base = raw.clone();
        let focus = operation_ref(&base, operation)?;
        Ok(Self {
            base,
            focus,
            operation,
        })
    }

    pub(in crate::resource_records::eagle::write) fn edit(
        &self,
        source: Option<(&Path, &str)>,
    ) -> Result<Draft, String> {
        let mut manifest = self.base.clone();
        let registration =
            successor::apply(&mut manifest, self.focus.as_deref(), self.operation, source)?;
        Ok(Draft {
            manifest,
            registration,
        })
    }

    pub(in crate::resource_records::eagle::write) fn plan(
        &self,
        eagle: &Eagle,
        loaded: &Loaded,
        source: Option<(&Path, &str)>,
        pending: bool,
    ) -> Result<(Draft, display::Plans), PrepareError> {
        let mut edit = self.edit(source)?;
        self.prepare_registration(eagle, loaded, &mut edit, pending)?;
        self.verify_candidate(eagle, loaded, &edit.manifest)?;
        let cards = display::plan(eagle, &self.base, &edit.manifest, self.focus.as_deref())?;
        Ok((edit, cards))
    }

    fn prepare_registration(
        &self,
        eagle: &Eagle,
        loaded: &Loaded,
        draft: &mut Draft,
        pending: bool,
    ) -> Result<(), PrepareError> {
        let Some(reg) = &mut draft.registration else {
            return Ok(());
        };
        if let Some(id) = receipt_key(self.operation) {
            reg.key = format!(
                "resource-next:request:v2:{}",
                sha(json!([eagle.library_id, id]).to_string().as_bytes())
            );
            reg.request_hash = Some(planning::request_hash(self.operation, Some(&reg.sha256))?);
            set_key(&mut draft.manifest, &reg.reference, &reg.key)?;
        }
        eagle.bind_registration(&loaded.manifest, self.operation, reg, pending)?;
        if let Some(id) = &reg.reuse {
            set_object_id(&mut draft.manifest, &reg.reference, id)?;
        }
        Ok(())
    }

    fn verify_candidate(
        &self,
        eagle: &Eagle,
        loaded: &Loaded,
        manifest: &Value,
    ) -> Result<(), String> {
        project_manifest(manifest, &eagle.library_id, &loaded.revision)?;
        eagle.verify_pack(manifest, self.operation)?;
        if matches!(self.operation, Operation::Successor { .. }) {
            let focus = self
                .focus
                .as_deref()
                .ok_or_else(|| "Eagle INVALID_REFERENCE".to_owned())?;
            eagle.verify_version_bindings(manifest, focus)?;
        }
        Ok(())
    }
}

fn allocate(manifest: &Value, target: &str) -> Result<String, String> {
    let id = match target {
        "auto" => manifest["idHighWater"]
            .as_u64()
            .and_then(|h| h.checked_add(1))
            .ok_or("Eagle ID_EXHAUSTED")?
            .to_string(),
        id if number(id)?.is_some() => id.to_owned(),
        _ => return Err("Eagle INVALID_OPERATION: expected positive decimal target ID".into()),
    };
    if resources(manifest)?.iter().any(|r| r["id"] == id) {
        return Err(format!("Eagle ID_CONFLICT: target {id} already occupied"));
    }
    Ok(id)
}

pub(super) fn base_record<'a>(m: &'a Value, id: &str) -> Result<&'a Value, String> {
    resources(m)?
        .iter()
        .find(|r| r["id"] == id)
        .ok_or_else(|| format!("Eagle INVALID_REFERENCE: unknown resource {id}"))
}

fn lineage_next(manifest: &Value, lineage: &str) -> Result<u64, String> {
    let mut max = 0;
    for v in resources(manifest)?
        .iter()
        .filter(|r| r["lineageId"] == lineage)
        .flat_map(|r| array(r, "versions"))
    {
        if let Some(n) = required(v, "id")?
            .strip_prefix('v')
            .map(number)
            .transpose()?
            .flatten()
        {
            max = max.max(n);
        }
    }
    max.checked_add(1)
        .ok_or_else(|| "Eagle VERSION_EXHAUSTED".into())
}

pub(in crate::resource_records::eagle::write) fn operation_ref(
    manifest: &Value,
    op: &Operation,
) -> Result<Option<String>, String> {
    match op {
        Operation::Successor {
            successor_of,
            target_id,
            ..
        } => successor_ref(manifest, successor_of, target_id.as_deref()).map(Some),
        Operation::RegisterAuto { .. } => Ok(Some(format!("{}@v1", allocate(manifest, "auto")?))),
        Operation::Register { reference, .. }
        | Operation::PackCreate { reference, .. }
        | Operation::MetadataUpdateRef { reference, .. } => {
            Ok(Some(ExactRef::parse(reference)?.version_ref()))
        }
        Operation::MetadataUpdate { id, .. } => correction_ref(manifest, id),
        _ => Ok(None),
    }
}

fn successor_ref(
    manifest: &Value,
    successor_of: &str,
    target: Option<&str>,
) -> Result<String, String> {
    let r = ExactRef::parse(successor_of)?;
    if r.member.is_some() {
        return Err("Eagle INVALID_REFERENCE: successor requires a version".into());
    }
    version(manifest, &r)?;
    let lineage = required(base_record(manifest, r.resource)?, "lineageId")?;
    let id = match target {
        Some(id) => allocate(manifest, id)?,
        None => r.resource.to_owned(),
    };
    Ok(format!("{id}@v{}", lineage_next(manifest, lineage)?))
}
fn correction_ref(manifest: &Value, id: &str) -> Result<Option<String>, String> {
    let resource = base_record(manifest, id)?;
    let versions = array(resource, "versions");
    match versions {
        // Historical Eagle records and collections may own metadata
        // without owning any version. This is not a version reference.
        [] if resource.get("lineageId").is_none() => Ok(None),
        [] => Err(format!(
            "Eagle INVALID_REFERENCE: no exact version exists for {id}"
        )),
        _ => Err(format!(
            "Eagle INVALID_REFERENCE: metadata update for {id} requires an exact whole-version ref (id@version); use show to find the version"
        )),
    }
}

#[cfg(test)]
mod correction_tests {
    use super::*;

    #[test]
    fn bare_version_error_explains_how_to_find_exact_ref() {
        let manifest = json!({"resources": [
            {"id": "one", "lineageId": "one", "versions": [{"id": "v1"}]}
        ]});
        let error = correction_ref(&manifest, "one").unwrap_err();
        assert!(error.contains("one"), "{error}");
        assert!(error.contains("exact whole-version ref"), "{error}");
        assert!(error.contains("show"), "{error}");
    }
}
