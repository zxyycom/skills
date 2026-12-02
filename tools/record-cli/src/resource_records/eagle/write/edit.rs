//! Construct one candidate manifest without performing any Eagle side effect.

pub(super) mod display;
pub(super) mod intent;
mod legacy;
mod pack;
pub(super) mod planning;
mod registration;
mod relations;
mod successor;
#[cfg(test)]
mod successor_tests;
mod target;
pub(in crate::resource_records::eagle) use legacy::baseline;
pub(super) use successor::receipt_key;
pub(super) use target::{Target, operation_ref};

pub(super) use self::pack::pack_targets;
use self::relations::edit_relation;
use self::{pack::create_pack, registration::register};
use super::{Draft, Operation, canonical_ref, required, resources};
use crate::resource_records::{eagle::projection::array, projection::ExactRef};
use serde_json::{Value, json};
use std::path::Path;

#[cfg(test)]
fn draft(
    manifest: &Value,
    operation: &Operation,
    source: Option<(&Path, &str)>,
) -> Result<Draft, String> {
    let migrated = baseline(manifest)?;
    Target::from_manifest(&migrated, operation)?.edit(source)
}

fn apply_existing(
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
        _ => Err("Eagle INVALID_OPERATION: not an existing edit".into()),
    }
}

/// The storage locator of the primary original is a whole-version ref, but
/// that ref selects a group in fetch once the version also has other members.
fn public_file_ref(version: &Value, file: &Value) -> Result<String, String> {
    let r = ExactRef::parse(required(file, "ref")?)?;
    if matches!(r.member, None | Some("main")) {
        if !array(version, "members").is_empty() || !array(version, "pack").is_empty() {
            return Ok(r.with_member("main").to_string());
        }
        return Ok(r.version_ref());
    }
    Ok(r.to_string())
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
    let file = file_at_version_mut(version, reference.member)?
        .ok_or_else(|| format!("Eagle INVALID_REFERENCE: no file at {text}"))?;
    file["objectId"] = json!(object_id);
    file["itemId"] = json!(object_id);
    Ok(())
}

pub(super) fn set_key(manifest: &mut Value, text: &str, key: &str) -> Result<(), String> {
    let r = ExactRef::parse(text)?;
    let v = version_mut(resource_mut(manifest, r.resource)?, r.version, false)?;
    let file =
        file_at_version_mut(v, r.member)?.ok_or("Eagle INVALID_REFERENCE: registration key")?;
    file["registrationKey"] = json!(key);
    Ok(())
}

fn file_at_version_mut<'a>(
    version: &'a mut Value,
    member: Option<&str>,
) -> Result<Option<&'a mut Value>, String> {
    match member {
        None | Some("main") => Ok(version.get_mut("file")),
        Some(id) => Ok(mutable_array(version, "members")?
            .iter_mut()
            .find(|f| f["id"] == id)),
    }
}

pub(super) fn version<'a>(manifest: &'a Value, r: &ExactRef<'_>) -> Result<&'a Value, String> {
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
