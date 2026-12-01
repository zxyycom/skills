//! Projection of a pinned Eagle manifest without interpreting its private paths.

mod objects;
mod relations;

use super::{index::Loaded, *};
use crate::resource_records::projection::{
    MemberTarget, Object, ProjectedMember, ProjectedRecord, ProjectedVersion, ReadAdapter,
    RecordKind, Snapshot, component,
};
pub(super) use objects::canonical_ref;
use objects::{Originals, frozen_alias};
use std::collections::HashSet;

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

fn version(
    value: &Value,
    record: &str,
    id: &str,
    originals: &mut Originals,
) -> Result<ProjectedVersion, String> {
    let reference = format!("{record}@{id}");
    let file = value
        .get("file")
        .map(|f| originals.project(f, &reference))
        .transpose()?;
    let pack = field_list(value, "pack")?;
    let owned = field_list(value, "members")?;
    if value.get("pack").is_some() && pack.is_empty() {
        return Err("Eagle INVALID_INDEX: empty frozen pack".into());
    }
    let mut ids = HashSet::new();
    let mut members = project_members(owned, &mut ids, |member, id| {
        originals
            .project(member, &format!("{reference}/{id}"))
            .map(MemberTarget::Object)
    })?;
    members.extend(project_members(pack, &mut ids, |member, _| {
        frozen_alias(member)
    })?);
    Ok(ProjectedVersion {
        id: id.into(),
        file,
        primary_member_id: None,
        members,
    })
}

fn project_members<'a>(
    entries: &'a [Value],
    ids: &mut HashSet<&'a str>,
    mut target: impl FnMut(&Value, &str) -> Result<MemberTarget, String>,
) -> Result<Vec<ProjectedMember>, String> {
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

pub(super) fn project_manifest(
    manifest: &Value,
    library_id: &str,
    revision: &str,
) -> Result<Snapshot, String> {
    let snapshot = project_index(manifest, library_id, revision)?;
    if let Some(record) = snapshot
        .records
        .iter()
        .find(|record| record.title.is_none())
    {
        return Err(format!(
            "Eagle MIGRATION_REQUIRED: missing or invalid non-empty title for {}; restore the formal title through one-time library maintenance and publish a verified fixed index",
            record.id
        ));
    }
    Ok(snapshot)
}

pub(super) fn inspect_untitled_ids(
    loaded: &Loaded,
    library_id: &str,
) -> Result<Vec<String>, String> {
    let snapshot = project_index(&loaded.manifest, library_id, &loaded.revision)?;
    Ok(snapshot
        .records
        .into_iter()
        .filter_map(|record| record.title.is_none().then_some(record.id))
        .collect())
}

// Only the daily entry point can return a snapshot to a consumer.
fn project_index(manifest: &Value, library_id: &str, revision: &str) -> Result<Snapshot, String> {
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
    let mut originals = Originals::default();
    values
        .iter()
        .map(|value| {
            let id = identifier(value, "id")?;
            if !ids.insert(id) {
                return Err("Eagle INVALID_INDEX: duplicate resource ID".into());
            }
            record(value, id, &mut originals)
        })
        .collect()
}

fn record(value: &Value, id: &str, originals: &mut Originals) -> Result<ProjectedRecord, String> {
    let versions = project_versions(field_list(value, "versions")?, id, originals)?;
    Ok(ProjectedRecord {
        id: id.into(),
        title: value["title"]
            .as_str()
            .filter(|title| !title.trim().is_empty() && !title.contains('\0'))
            .map(str::to_owned),
        indexed_body: optional(value, "body")?,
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
    originals: &mut Originals,
) -> Result<Vec<ProjectedVersion>, String> {
    let mut ids = HashSet::new();
    entries
        .iter()
        .map(|entry| {
            let version_id = identifier(entry, "id")?;
            if !ids.insert(version_id) {
                return Err("Eagle INVALID_INDEX: duplicate version ID".into());
            }
            version(entry, id, version_id, originals)
        })
        .collect()
}

fn record_kind(value: &Value, no_versions: bool) -> Result<RecordKind, String> {
    match value.get("kind") {
        None => Ok(RecordKind::Resource),
        Some(Value::String(kind)) if kind == "resource" => Ok(RecordKind::Resource),
        Some(Value::String(kind)) if kind == "collection" && no_versions => {
            Ok(RecordKind::Collection)
        }
        _ => Err("Eagle INVALID_INDEX: invalid record kind or collection versions".into()),
    }
}
