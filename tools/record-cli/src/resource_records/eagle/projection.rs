//! Projection of a pinned Eagle manifest without interpreting its private paths.

mod relations;

use super::{index::Loaded, *};
use crate::resource_records::projection::{
    ExactRef, MemberTarget, Object, ProjectedMember, ProjectedRecord, ProjectedVersion,
    ReadAdapter, RecordKind, Snapshot, component,
};
use std::collections::{HashMap, HashSet};

impl ReadAdapter for Eagle {
    fn current(&self) -> Result<Snapshot, String> {
        let loaded = self.load()?;
        let snapshot = self.project(&loaded)?;
        self.mirror_index(&loaded)?;
        self.read_snapshot.replace(Some(loaded));
        Ok(snapshot)
    }

    fn detail(&self, snapshot: &Snapshot, id: &str) -> Result<Value, String> {
        let pinned = self.read_snapshot.borrow();
        let loaded = pinned
            .as_ref()
            .filter(|p| p.revision == snapshot.revision && self.library_id == snapshot.library_id)
            .ok_or("Eagle STALE_INDEX: detail requires its pinned snapshot")?;
        let id = id.split('@').next().unwrap_or(id);
        let mut resource = resources(&loaded.manifest)?
            .iter()
            .find(|r| r["id"] == id)
            .cloned()
            .ok_or("Eagle RECORD_NOT_FOUND")?;
        for file in files_mut(&mut resource) {
            if let Some(file) = file.as_object_mut() {
                file.shift_remove("objectId");
                file.shift_remove("itemId");
                file.shift_remove("registrationKey");
            }
        }
        let edges: Vec<_> = snapshot
            .edges
            .iter()
            .filter(|edge| {
                edge.from.split('@').next() == Some(id)
                    || edge.to.as_deref().and_then(|to| to.split('@').next()) == Some(id)
            })
            .collect();
        Ok(json!({"resource":resource, "relations":edges}))
    }

    fn open_object(&self, snapshot: &Snapshot, object: &Object) -> Result<Box<dyn Read>, String> {
        let matches = |o: &Object| o.locator == object.locator && o.sha256 == object.sha256;
        if snapshot.library_id != self.library_id
            || !snapshot.records.iter().flat_map(|r| &r.versions).any(|v| {
                v.file.as_ref().is_some_and(matches)
                    || v.members
                        .iter()
                        .any(|m| matches!(&m.target, MemberTarget::Object(o) if matches(o)))
            })
        {
            return Err("Eagle INVALID_OBJECT: locator not bound by this snapshot".into());
        }
        Ok(Box::new(
            self.open_bound_object(&object.locator, &object.sha256)?,
        ))
    }

    fn verify_fetch(&self, snapshot: &Snapshot, _id: &str) -> Result<(), String> {
        let loaded = self.read_snapshot.borrow();
        loaded
            .as_ref()
            .filter(|p| p.revision == snapshot.revision && self.library_id == snapshot.library_id)
            .ok_or("Eagle STALE_INDEX: fetch requires its pinned snapshot")?;
        self.require_current(&snapshot.revision)
    }
}

impl Eagle {
    pub(super) fn project(&self, loaded: &Loaded) -> Result<Snapshot, String> {
        project_manifest(&loaded.manifest, &self.library_id, &loaded.revision)
    }
}

pub(super) fn resources(manifest: &Value) -> Result<&Vec<Value>, String> {
    manifest["resources"]
        .as_array()
        .ok_or_else(|| "Eagle INVALID_INDEX: resources array".into())
}

pub(super) fn files(resource: &Value) -> impl Iterator<Item = &Value> {
    array(resource, "versions").iter().flat_map(|version| {
        version
            .get("file")
            .into_iter()
            .chain(array(version, "members"))
    })
}

fn files_mut(resource: &mut Value) -> impl Iterator<Item = &mut Value> {
    resource
        .get_mut("versions")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .flat_map(|v| {
            v.as_object_mut()
                .into_iter()
                .flat_map(|fields| fields.iter_mut())
                .flat_map(|(key, value)| match key.as_str() {
                    "members" => value
                        .as_array_mut()
                        .map(Vec::as_mut_slice)
                        .unwrap_or(&mut [])
                        .iter_mut(),
                    "file" => std::slice::from_mut(value).iter_mut(),
                    _ => [].iter_mut(),
                })
        })
}

pub(super) fn array<'a>(value: &'a Value, field: &str) -> &'a [Value] {
    value[field].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn field_list<'a>(value: &'a Value, field: &str) -> Result<&'a [Value], String> {
    if value.get(field).is_some() && !value[field].is_array() {
        return Err(format!("Eagle INVALID_INDEX: {field} must be an array"));
    }
    Ok(array(value, field))
}

pub(super) fn required<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    value[field]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Eagle INVALID_INDEX: missing/invalid {field}"))
}

fn identifier<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    let id = required(value, field)?;
    if !component(id) {
        return Err(format!(
            "Eagle INVALID_INDEX: invalid {field} reference component"
        ));
    }
    Ok(id)
}

fn optional(value: &Value, field: &str) -> Result<Option<String>, String> {
    value
        .get(field)
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("Eagle INVALID_INDEX: invalid {field}"))
        })
        .transpose()
}

fn strings(value: &Value, field: &str) -> Result<Vec<String>, String> {
    field_list(value, field)?
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("Eagle INVALID_INDEX: invalid {field} entry"))
        })
        .collect()
}

pub(super) fn canonical_ref(text: &str) -> Result<String, String> {
    let mut reference = ExactRef::parse(text)?;
    if reference.member == Some("main") {
        reference.member = None;
    }
    Ok(reference.to_string())
}

fn object(
    value: &Value,
    expected: &str,
    digests: &mut HashMap<String, String>,
) -> Result<Object, String> {
    let (id, hash) = object_identity(value, expected)?;
    if let Some(prior) = digests.insert(id.into(), hash.into())
        && prior != hash
    {
        return Err(format!(
            "Eagle INVALID_OBJECT: conflicting fingerprints for {id}"
        ));
    }
    Ok(Object {
        locator: id.into(),
        sha256: hash.into(),
        filename: optional(value, "filename")?,
    })
}

fn object_identity<'a>(value: &'a Value, expected: &str) -> Result<(&'a str, &'a str), String> {
    let id = required(value, "objectId")?;
    let hash = required(value, "sha256")?;
    required(value, "registrationKey")?;
    if !valid_item_id(id)
        || !valid_hash(hash)
        || canonical_ref(required(value, "ref")?)? != expected
        || value.get("itemId").is_some_and(|item| item != id)
    {
        return Err(format!(
            "Eagle INVALID_OBJECT: invalid object identity for {expected}"
        ));
    }
    Ok((id, hash))
}

fn version(
    value: &Value,
    record: &str,
    id: &str,
    digests: &mut HashMap<String, String>,
) -> Result<ProjectedVersion, String> {
    let reference = format!("{record}@{id}");
    let file = value
        .get("file")
        .map(|f| object(f, &reference, digests))
        .transpose()?;
    let pack = field_list(value, "pack")?;
    let owned = field_list(value, "members")?;
    if value.get("pack").is_some() && (pack.is_empty() || file.is_some() || !owned.is_empty()) {
        return Err("Eagle INVALID_INDEX: inconsistent frozen pack".into());
    }
    let members = if pack.is_empty() {
        project_members(owned, |member, id| {
            object(member, &format!("{reference}/{id}"), digests).map(MemberTarget::Object)
        })
    } else {
        project_members(pack, |member, _| alias(member))
    }?;
    Ok(ProjectedVersion {
        id: id.into(),
        file,
        primary_member_id: None,
        members,
    })
}

fn project_members(
    entries: &[Value],
    mut target: impl FnMut(&Value, &str) -> Result<MemberTarget, String>,
) -> Result<Vec<ProjectedMember>, String> {
    let mut ids = HashSet::new();
    entries
        .iter()
        .map(|member| {
            let id = identifier(member, "id")?;
            if id == "main" || !ids.insert(id) {
                return Err("Eagle INVALID_INDEX: duplicate or reserved member ID".into());
            }
            Ok(ProjectedMember {
                id: id.into(),
                target: target(member, id)?,
            })
        })
        .collect()
}

fn alias(member: &Value) -> Result<MemberTarget, String> {
    let hash = required(member, "sha256")?;
    if !valid_hash(hash) {
        return Err("Eagle INVALID_INDEX: invalid pack fingerprint".into());
    }
    Ok(MemberTarget::Alias {
        reference: ExactRef::parse(required(member, "target")?)?.to_string(),
        sha256: Some(hash.into()),
    })
}

pub(super) fn project_manifest(
    manifest: &Value,
    library_id: &str,
    revision: &str,
) -> Result<Snapshot, String> {
    let records = project_records(resources(manifest)?)?;
    let edges = relations::project(field_list(manifest, "relations")?, &records)?;
    Ok(Snapshot {
        library_id: library_id.into(),
        revision: revision.into(),
        records,
        edges,
    })
}

fn project_records(values: &[Value]) -> Result<Vec<ProjectedRecord>, String> {
    let mut ids = HashSet::new();
    let mut digests = HashMap::new();
    values
        .iter()
        .map(|value| {
            let id = identifier(value, "id")?;
            if !ids.insert(id) {
                return Err("Eagle INVALID_INDEX: duplicate resource ID".into());
            }
            record(value, id, &mut digests)
        })
        .collect()
}

fn record(
    value: &Value,
    id: &str,
    digests: &mut HashMap<String, String>,
) -> Result<ProjectedRecord, String> {
    let versions = project_versions(field_list(value, "versions")?, id, digests)?;
    Ok(ProjectedRecord {
        id: id.into(),
        title: optional(value, "title")?,
        kind: record_kind(value, versions.is_empty())?,
        tags: strings(value, "tags")?,
        collections: strings(value, "collections")?,
        uses: strings(value, "uses")?,
        versions,
    })
}

fn project_versions(
    entries: &[Value],
    id: &str,
    digests: &mut HashMap<String, String>,
) -> Result<Vec<ProjectedVersion>, String> {
    let mut ids = HashSet::new();
    entries
        .iter()
        .map(|entry| {
            let version_id = identifier(entry, "id")?;
            if !ids.insert(version_id) {
                return Err("Eagle INVALID_INDEX: duplicate version ID".into());
            }
            version(entry, id, version_id, digests)
        })
        .collect()
}

fn record_kind(value: &Value, no_versions: bool) -> Result<RecordKind, String> {
    match value.get("kind").and_then(Value::as_str) {
        None | Some("resource") => Ok(RecordKind::Resource),
        Some("collection") if no_versions => Ok(RecordKind::Collection),
        _ => Err("Eagle INVALID_INDEX: invalid record kind or collection versions".into()),
    }
}
