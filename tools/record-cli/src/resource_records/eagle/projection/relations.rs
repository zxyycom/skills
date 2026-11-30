//! Project stored relations and frozen-member edges from one manifest.

use super::{optional, required};
use crate::resource_records::projection::{Edge, ExactRef, MemberTarget, ProjectedRecord};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub(super) fn project(values: &[Value], records: &[ProjectedRecord]) -> Result<Vec<Edge>, String> {
    let mut ids = HashSet::new();
    let mut edges = values
        .iter()
        .map(|value| stored(value, &mut ids))
        .collect::<Result<Vec<_>, _>>()?;
    append_members(&mut edges, records)?;
    Ok(edges)
}

fn stored(value: &Value, ids: &mut HashSet<String>) -> Result<Edge, String> {
    let id = required(value, "id")?.to_owned();
    if !ids.insert(id.clone()) {
        return Err("Eagle INVALID_INDEX: duplicate relation ID".into());
    }
    let (to, terminal) = endpoint(value)?;
    Ok(Edge {
        id: Some(id),
        from: ExactRef::parse(required(value, "from")?)?.to_string(),
        to,
        kind: required(value, "type")?.to_owned(),
        evidence: optional(value, "evidence")?.map(Value::String),
        terminal,
        role: optional(value, "role")?,
        order: order(value)?,
    })
}

fn endpoint(value: &Value) -> Result<(Option<String>, Option<Value>), String> {
    let target = required(value, "to")?;
    match value.get("terminal") {
        None | Some(Value::Bool(false)) => Ok((Some(ExactRef::parse(target)?.to_string()), None)),
        Some(Value::Bool(true)) => Ok((None, Some(json!({"target":target})))),
        _ => Err("Eagle INVALID_INDEX: malformed relation terminal".into()),
    }
}

fn order(value: &Value) -> Result<Option<u64>, String> {
    value
        .get("order")
        .map(|entry| {
            entry
                .as_u64()
                .filter(|number| *number > 0)
                .ok_or_else(|| "Eagle INVALID_INDEX: invalid relation order".into())
        })
        .transpose()
}

fn append_members(edges: &mut Vec<Edge>, records: &[ProjectedRecord]) -> Result<(), String> {
    let mut members = frozen_members(records).peekable();
    if members.peek().is_none() {
        return Ok(());
    }
    let originals = direct_fingerprints(records);
    let by_source = stored_members(edges);
    let mut derived = Vec::new();
    for (from, target, digest) in members {
        if originals.get(target).copied() != Some(digest) {
            return Err(format!(
                "Eagle INVALID_INDEX: frozen member {from} does not match an exact original at {target}"
            ));
        }
        if !by_source.contains(&(from.as_str(), target)) {
            derived.push(Edge {
                id: None,
                from,
                to: Some(target.into()),
                kind: "member".into(),
                role: None,
                order: None,
                evidence: None,
                terminal: None,
            });
        }
    }
    edges.extend(derived);
    Ok(())
}

fn stored_members(edges: &[Edge]) -> HashSet<(&str, &str)> {
    edges
        .iter()
        .filter(|edge| edge.kind == "member")
        .filter_map(|edge| edge.to.as_deref().map(|to| (edge.from.as_str(), to)))
        .collect()
}

fn frozen_members(records: &[ProjectedRecord]) -> impl Iterator<Item = (String, &str, &str)> {
    records.iter().flat_map(|record| {
        record.versions.iter().flat_map(|version| {
            version
                .members
                .iter()
                .filter_map(|member| match &member.target {
                    MemberTarget::Alias {
                        reference,
                        sha256: Some(sha256),
                    } => Some((
                        format!("{}@{}/{}", record.id, version.id, member.id),
                        reference.as_str(),
                        sha256.as_str(),
                    )),
                    _ => None,
                })
        })
    })
}

fn direct_fingerprints(records: &[ProjectedRecord]) -> HashMap<String, &str> {
    let mut originals = HashMap::new();
    for record in records {
        for version in &record.versions {
            let reference = format!("{}@{}", record.id, version.id);
            if let Some(file) = &version.file {
                // Older packs may have pinned this original with a bare version.
                originals.insert(reference.clone(), file.sha256.as_str());
                originals.insert(format!("{reference}/main"), file.sha256.as_str());
            }
            for member in &version.members {
                if let MemberTarget::Object(file) = &member.target {
                    originals.insert(format!("{reference}/{}", member.id), file.sha256.as_str());
                }
            }
        }
    }
    originals
}
