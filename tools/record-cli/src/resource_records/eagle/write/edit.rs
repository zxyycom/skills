//! Construct one candidate manifest without performing any Eagle side effect.

mod pack;
mod registration;
mod relations;

pub(super) use self::pack::pack_targets;
use self::relations::edit_relation;
use self::{pack::create_pack, registration::register};
use super::{Draft, Operation, canonical_ref, required, resources};
use crate::resource_records::{eagle::projection::array, projection::ExactRef};
use serde_json::{Value, json};
use std::path::Path;

pub(super) fn draft(
    manifest: &Value,
    operation: &Operation,
    source: Option<(&Path, &str)>,
) -> Result<Draft, String> {
    let mut candidate = manifest.clone();
    let registration = apply_edit(&mut candidate, operation, source)?;
    Ok(Draft {
        manifest: candidate,
        registration,
    })
}

fn apply_edit(
    candidate: &mut Value,
    operation: &Operation,
    source: Option<(&Path, &str)>,
) -> Result<Option<super::Registration>, String> {
    match operation {
        Operation::Register {
            reference,
            metadata,
            ..
        } => {
            let source =
                source.ok_or("Eagle INVALID_SOURCE: registration has no verified source")?;
            register(candidate, reference, source, metadata).map(Some)
        }
        Operation::MetadataUpdate { id, expected, set } => {
            update_metadata(candidate, id, to_value(expected)?, to_value(set)?)?;
            Ok(None)
        }
        Operation::PackCreate {
            reference,
            title,
            members,
        } => {
            let pairs = members.iter().map(|m| (m.id.as_str(), m.target.as_str()));
            create_pack(candidate, reference, title.as_deref(), pairs)?;
            Ok(None)
        }
        Operation::RelationAdd { .. }
        | Operation::RelationUpdate { .. }
        | Operation::RelationRemove { .. } => edit_relation(candidate, operation).map(|()| None),
    }
}

fn update_metadata(
    candidate: &mut Value,
    id: &str,
    expected: Value,
    set: Value,
) -> Result<(), String> {
    let resource = resource_mut(candidate, id)?;
    for (field, value) in expected.as_object().into_iter().flatten() {
        if metadata_value(resource, field) != *value {
            return Err(format!("Eagle PRECONDITION_FAILED: {id}.{field}"));
        }
    }
    for (field, value) in set.as_object().into_iter().flatten() {
        resource[field] = value.clone();
    }
    Ok(())
}

pub(super) fn exact_file<'a>(manifest: &'a Value, reference: &str) -> Result<&'a Value, String> {
    let reference = ExactRef::parse(reference)?;
    find_file(manifest, reference)?
        .ok_or_else(|| format!("Eagle INVALID_REFERENCE: no direct file at {reference}"))
}

pub(super) fn find_file<'a>(
    manifest: &'a Value,
    reference: ExactRef<'_>,
) -> Result<Option<&'a Value>, String> {
    Ok(find_version(manifest, reference)?.and_then(|v| file_at_version(v, reference.member)))
}

fn file_at_version<'a>(version: &'a Value, member: Option<&str>) -> Option<&'a Value> {
    match member {
        None | Some("main") => version.get("file"),
        Some(id) => array(version, "members").iter().find(|f| f["id"] == id),
    }
}

pub(super) fn set_object_id(
    manifest: &mut Value,
    text: &str,
    object_id: &str,
) -> Result<(), String> {
    let reference = ExactRef::parse(text)?;
    let resource = resource_mut(manifest, reference.resource)?;
    let version = version_mut(resource, reference.version, false)?;
    let file = match reference.member {
        None | Some("main") => version.get_mut("file"),
        Some(id) => mutable_array(version, "members")?
            .iter_mut()
            .find(|f| f["id"] == id),
    }
    .ok_or_else(|| format!("Eagle INVALID_REFERENCE: no file at {text}"))?;
    file["objectId"] = json!(object_id);
    file["itemId"] = json!(object_id);
    Ok(())
}

fn version<'a>(manifest: &'a Value, r: &ExactRef<'_>) -> Result<&'a Value, String> {
    find_version(manifest, *r)?.ok_or_else(|| {
        format!(
            "Eagle INVALID_REFERENCE: version not found {}",
            r.version_ref()
        )
    })
}

fn find_version<'a>(manifest: &'a Value, r: ExactRef<'_>) -> Result<Option<&'a Value>, String> {
    Ok(resources(manifest)?
        .iter()
        .find(|resource| resource["id"] == r.resource)
        .and_then(|resource| {
            array(resource, "versions")
                .iter()
                .find(|v| v["id"] == r.version)
        }))
}

fn resource_mut<'a>(manifest: &'a mut Value, id: &str) -> Result<&'a mut Value, String> {
    mutable_array(manifest, "resources")?
        .iter_mut()
        .find(|r| r["id"] == id)
        .ok_or_else(|| format!("Eagle PRECONDITION_FAILED: resource not found {id}"))
}

fn definition_resource<'a>(
    manifest: &'a mut Value,
    id: &str,
    title: Option<&str>,
) -> Result<(&'a mut Value, bool), String> {
    let records = mutable_array(manifest, "resources")?;
    if let Some(i) = records.iter().position(|r| r["id"] == id) {
        let resource = &mut records[i];
        if title.is_some_and(|title| resource["title"] != title) {
            return Err(format!(
                "Eagle PRECONDITION_FAILED: title differs for {id}; use metadata-update to rename"
            ));
        }
        return Ok((resource, false));
    }
    let title = title
        .filter(|title| !title.trim().is_empty() && !title.contains('\0'))
        .ok_or_else(|| format!("Eagle TITLE_REQUIRED: supply a non-empty title on the first register or pack-create for {id}"))?;
    records.push(json!({
        "id":id,"title":title,"tags":[],"collections":[],"uses":[],"body":"","versions":[]
    }));
    Ok((records.last_mut().expect("just appended"), true))
}

fn version_mut<'a>(
    resource: &'a mut Value,
    id: &str,
    create: bool,
) -> Result<&'a mut Value, String> {
    if create && resource.get("versions").is_none() {
        resource["versions"] = json!([]);
    }
    let versions = mutable_array(resource, "versions")?;
    if let Some(i) = versions.iter().position(|r| r["id"] == id) {
        return Ok(&mut versions[i]);
    }
    if !create {
        return Err(format!("Eagle PRECONDITION_FAILED: version not found {id}"));
    }
    versions.push(json!({"id":id,"members":[]}));
    let i = versions.len() - 1;
    Ok(&mut versions[i])
}

fn mutable_array<'a>(value: &'a mut Value, field: &str) -> Result<&'a mut Vec<Value>, String> {
    value
        .get_mut(field)
        .and_then(Value::as_array_mut)
        .ok_or_else(|| format!("Eagle INVALID_INDEX: invalid {field} array"))
}

fn metadata_value(resource: &Value, field: &str) -> Value {
    resource.get(field).cloned().unwrap_or_else(|| match field {
        "body" => json!(""),
        "title" => Value::Null,
        _ => json!([]),
    })
}

pub(super) fn storage_ref(canonical: &str) -> String {
    canonical.replace('/', "#")
}

fn to_value<T: serde::Serialize>(data: T) -> Result<Value, String> {
    serde_json::to_value(data).map_err(|e| format!("Eagle edit encoding: {e}"))
}
