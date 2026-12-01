//! Registration preconditions and the candidate manifest slot; no import.

use super::*;
use crate::resource_records::batch::Metadata;
use crate::resource_records::eagle::write::Registration;
use crate::resource_records::eagle::{projection::files, sha, valid_hash, write::PENDING_OBJECT};

pub(super) fn register(
    manifest: &mut Value,
    reference: &str,
    source: (&Path, &str),
    metadata: &Metadata,
) -> Result<Registration, String> {
    let input = ExactRef::parse(reference)?;
    if input.member == Some("main") {
        return Err("Eagle INVALID_REFERENCE: register main without a member suffix".into());
    }
    let reference = input.to_string();
    let (source, digest) = source;
    let filename = source_filename(source, digest)?;
    let existing = find_file(manifest, input)?;
    let key = registration_key(manifest, &reference, digest, existing)?;
    let registration = Registration {
        reference,
        key,
        sha256: digest.into(),
        source: source.into(),
        filename: filename.into(),
        fresh: existing.is_none(),
        reuse: None,
        request_hash: None,
    };
    add_to_candidate(manifest, input, metadata, &registration)?;
    Ok(registration)
}

fn add_to_candidate(
    manifest: &mut Value,
    input: ExactRef<'_>,
    metadata: &Metadata,
    registration: &Registration,
) -> Result<(), String> {
    if let Some(v) = find_version(manifest, input)?.filter(|v| v.get("snapshot").is_some()) {
        verify_snapshot_registration(manifest, v, input, metadata, registration.fresh)?;
    } else {
        let (resource, created) =
            definition_resource(manifest, input.resource, metadata.title.as_deref())?;
        bind_metadata(resource, to_value(metadata)?, created)?;
    }
    if registration.fresh {
        insert_file(resource_mut(manifest, input.resource)?, input, registration)?;
    }
    Ok(())
}

fn verify_snapshot_registration(
    manifest: &Value,
    version: &Value,
    input: ExactRef<'_>,
    metadata: &Metadata,
    fresh: bool,
) -> Result<(), String> {
    let values = &version["snapshot"];
    if metadata
        .title
        .as_ref()
        .is_some_and(|t| values["title"] != *t)
    {
        return Err("Eagle PRECONDITION_FAILED: title differs for the exact version".into());
    }
    bind_metadata(&mut values.clone(), to_value(metadata)?, false)?;
    if fresh {
        require_extendable(manifest, version, &input.version_ref())?;
    }
    Ok(())
}

fn require_extendable(manifest: &Value, version: &Value, text: &str) -> Result<(), String> {
    let published_request = manifest["receipts"]
        .as_object()
        .into_iter()
        .flat_map(|map| map.values())
        .any(|r| r["summary"]["ref"] == text);
    if !version["parent"].is_null()
        || published_request
        || resources(manifest)?
            .iter()
            .flat_map(|r| array(r, "versions"))
            .any(|v| v["parent"] == text)
    {
        return Err(
            "Eagle PRECONDITION_FAILED: cannot extend the published version's original bindings"
                .into(),
        );
    }
    Ok(())
}

pub(super) fn source_filename<'a>(source: &'a Path, digest: &str) -> Result<&'a str, String> {
    if !source.is_absolute() || !valid_hash(digest) {
        return Err(
            "Eagle INVALID_SOURCE: registration needs an absolute path and verified SHA-256".into(),
        );
    }
    source
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .ok_or_else(|| "Eagle INVALID_SOURCE: missing Unicode filename".into())
}

fn registration_key(
    manifest: &Value,
    reference: &str,
    digest: &str,
    existing: Option<&Value>,
) -> Result<String, String> {
    let key = match existing {
        Some(file) if file["sha256"] == digest => required(file, "registrationKey")?.to_owned(),
        Some(_) => {
            return Err("Eagle OBJECT_CONFLICT: reference already has different bytes".into());
        }
        None => new_key(manifest, reference)?,
    };
    require_unique_key(manifest, reference, &key)?;
    Ok(key)
}

fn require_unique_key(manifest: &Value, reference: &str, key: &str) -> Result<(), String> {
    for file in resources(manifest)?
        .iter()
        .flat_map(files)
        .filter(|f| f["registrationKey"] == key)
    {
        if canonical_ref(required(
            file,
            if file.get("originRef").is_some() {
                "originRef"
            } else {
                "ref"
            },
        )?)? != reference
        {
            return Err(
                "Eagle OBJECT_CONFLICT: registration key already bound to another reference".into(),
            );
        }
    }
    Ok(())
}

fn new_key(manifest: &Value, reference: &str) -> Result<String, String> {
    let identity = [required(manifest, "libraryId")?, &storage_ref(reference)];
    let bytes = serde_json::to_vec(&identity).map_err(|e| e.to_string())?;
    Ok(format!("resource-next:batch:v1:{}", sha(&bytes)))
}

fn bind_metadata(resource: &mut Value, metadata: Value, created: bool) -> Result<(), String> {
    if resource["kind"] == "collection" {
        return Err("Eagle UNSUPPORTED: collections cannot own originals".into());
    }
    for (field, value) in metadata.as_object().into_iter().flatten() {
        if field == "title" {
            continue; // Only definition_resource can bind the initial title.
        }
        if created {
            resource[field] = value.clone();
        } else if !compatible(value, &metadata_value(resource, field)) {
            return Err(format!(
                "Eagle PRECONDITION_FAILED: registration metadata {field}"
            ));
        }
    }
    Ok(())
}

fn compatible(requested: &Value, existing: &Value) -> bool {
    match requested.as_array() {
        Some(subset) => existing
            .as_array()
            .is_some_and(|list| subset.iter().all(|value| list.contains(value))),
        None => requested == "" || requested == existing,
    }
}

pub(super) fn insert_file(
    resource: &mut Value,
    input: ExactRef<'_>,
    registration: &Registration,
) -> Result<(), String> {
    let version = version_mut(resource, input.version, true)?;
    if version.get("pack").is_some() {
        return Err("Eagle PRECONDITION_FAILED: cannot change a frozen pack".into());
    }
    let mut file = json!({
        "ref":storage_ref(&registration.reference),"sha256":registration.sha256,
        "registrationKey":registration.key,"objectId":PENDING_OBJECT,
        "itemId":PENDING_OBJECT,"filename":registration.filename
    });
    if let Some(member) = input.member {
        let members = mutable_array(version, "members").map_err(|_| {
            "Eagle PRECONDITION_FAILED: existing version does not declare a members array; use a new version"
        })?;
        file["id"] = json!(member);
        members.push(file);
    } else {
        version["file"] = file;
    }
    Ok(())
}
