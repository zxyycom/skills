use super::{array, resources};
use crate::resource_records::projection::{ExactRef, Snapshot, VersionFacts};
use serde_json::{Value, json};

pub(in crate::resource_records::eagle) fn read(
    manifest: &Value,
    snapshot: &Snapshot,
    target: &str,
) -> Result<Value, String> {
    let exact = target
        .contains('@')
        .then(|| ExactRef::parse(target))
        .transpose()?;
    let id = exact.map_or(target, |r| r.resource);
    let raw = resources(manifest)?
        .iter()
        .find(|r| r["id"] == id)
        .ok_or("Eagle RECORD_NOT_FOUND")?;
    let selected = exact.and_then(|r| {
        snapshot
            .version_index
            .versions
            .get(&r.version_ref())
            .map(|facts| (r, facts))
    });
    let mut resource = match selected {
        Some((r, facts)) => exact_resource(raw, r, facts)?,
        None => raw.clone(),
    };
    redact_bindings(&mut resource);
    let matches = |endpoint: &str| endpoint_matches(endpoint, id, selected.map(|(r, _)| r));
    let relations: Vec<_> = snapshot
        .edges
        .iter()
        .filter(|e| matches(&e.from) || e.to.as_deref().is_some_and(matches))
        .collect();
    Ok(json!({"resource":resource, "relations":relations}))
}

fn redact_bindings(resource: &mut Value) {
    for version in resource
        .get_mut("versions")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some(file) = version.get_mut("file") {
            redact(file);
        }
        for member in version
            .get_mut("members")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            redact(member);
        }
    }
}

fn redact(binding: &mut Value) {
    if let Some(fields) = binding.as_object_mut() {
        for key in ["objectId", "itemId", "registrationKey"] {
            fields.shift_remove(key);
        }
    }
}

fn endpoint_matches(endpoint: &str, id: &str, selected: Option<ExactRef<'_>>) -> bool {
    match selected {
        Some(r) => {
            ExactRef::parse(endpoint).is_ok_and(|e| e == r || r.member.is_none() && e.whole() == r)
        }
        None => endpoint.split('@').next() == Some(id),
    }
}

fn exact_resource(
    raw: &Value,
    reference: ExactRef<'_>,
    facts: &VersionFacts,
) -> Result<Value, String> {
    let version = array(raw, "versions")
        .iter()
        .find(|v| v["id"] == reference.version)
        .ok_or("Eagle RECORD_NOT_FOUND: version")?;
    let mut result = json!(facts.snapshot);
    result["id"] = json!(reference.resource);
    result["lineageId"] = raw["lineageId"].clone();
    result["versions"] = json!([version]);
    Ok(result)
}
