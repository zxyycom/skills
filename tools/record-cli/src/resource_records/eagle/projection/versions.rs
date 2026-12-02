//! Verify the successor manifest once. Querying a version never replays its ancestors.
use super::{array, canonical_ref, identifier, required, resources};
use crate::resource_records::projection::{
    Edge, ExactRef, VersionFacts, VersionIndex, VersionMetadata,
};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub(super) fn project(manifest: &Value, edges: &mut Vec<Edge>) -> Result<VersionIndex, String> {
    let current = manifest["currentByLineage"]
        .as_object()
        .ok_or("Eagle INVALID_INDEX: currentByLineage must be an object")?;
    let mut index = VersionIndex::default();
    let mut lineages = HashMap::new();
    let mut originals = OriginalSlots::default();
    for resource in resources(manifest)? {
        index_versions(resource, current, &mut index, &mut lineages)?;
        originals.index_resource(resource)?;
    }
    check_current(current, &lineages)?;
    append_parents(&index, &lineages, edges)?;
    index.reused = originals.verified_origins(&lineages)?;
    Ok(index)
}

fn index_versions<'a>(
    resource: &'a Value,
    current: &serde_json::Map<String, Value>,
    index: &mut VersionIndex,
    lineages: &mut HashMap<String, &'a str>,
) -> Result<(), String> {
    for version in array(resource, "versions") {
        let lineage = identifier(resource, "lineageId")?;
        let endpoint = format!("{}@{}", required(resource, "id")?, required(version, "id")?);
        let active = super::super::index::version_current(current.get(lineage), version, &endpoint);
        index
            .versions
            .insert(endpoint.clone(), facts(version, active, &endpoint)?);
        lineages.insert(endpoint, lineage);
    }
    Ok(())
}

fn check_current(
    current: &serde_json::Map<String, Value>,
    lineages: &HashMap<String, &str>,
) -> Result<(), String> {
    for (lineage, value) in current {
        let endpoint = value
            .as_str()
            .ok_or("Eagle INVALID_INDEX: non-string current reference")?;
        if lineages.get(endpoint).copied() != Some(lineage.as_str()) {
            return Err(format!(
                "Eagle INVALID_INDEX: currentByLineage[{lineage}] is not a version in its lineage"
            ));
        }
    }
    Ok(())
}

fn facts(version: &Value, current: Option<bool>, endpoint: &str) -> Result<VersionFacts, String> {
    let snapshot: VersionMetadata = serde_json::from_value(version["snapshot"].clone())
        .map_err(|e| format!("Eagle INVALID_INDEX: {endpoint}.snapshot: {e}"))?;
    if snapshot.title.trim().is_empty() || snapshot.title.contains('\0') {
        return Err(format!(
            "Eagle INVALID_INDEX: {endpoint}.snapshot.title must be non-empty"
        ));
    }
    let legacy_basis = match version.get("snapshotBasis") {
        None => false,
        Some(basis) if basis == "legacy-record" => true,
        _ => {
            return Err(format!(
                "Eagle INVALID_INDEX: invalid {endpoint}.snapshotBasis"
            ));
        }
    };
    let parent = match version.get("parent") {
        Some(Value::Null) => None,
        Some(Value::String(parent)) => Some(parent.clone()),
        _ => {
            return Err(format!(
                "Eagle INVALID_INDEX: invalid or absent {endpoint}.parent"
            ));
        }
    };
    Ok(VersionFacts {
        snapshot,
        current,
        parent,
        legacy_basis,
    })
}

fn append_parents(
    index: &VersionIndex,
    lineages: &HashMap<String, &str>,
    edges: &mut Vec<Edge>,
) -> Result<(), String> {
    let stored = checked_stored_parents(index, edges)?;
    let mut derived = Vec::new();
    for (from, facts) in &index.versions {
        let Some(parent) = &facts.parent else {
            continue;
        };
        if lineages.get(parent) != lineages.get(from) {
            return Err(format!(
                "Eagle INVALID_INDEX: {from}.parent is not a version in its lineage"
            ));
        }
        if !stored.contains(from.as_str()) {
            derived.push(Edge {
                id: None,
                from: from.clone(),
                to: Some(parent.clone()),
                kind: "version-parent".into(),
                role: None,
                order: None,
                evidence: None,
                terminal: None,
            });
        }
    }
    check_parent_cycles(index)?;
    derived.sort_by(|a, b| a.from.cmp(&b.from));
    edges.extend(derived);
    Ok(())
}

/// A pre-existing whole-version edge can confirm a declared parent, not a second parent.
/// Versions without a declared parent retain their legacy relations unchanged.
fn checked_stored_parents<'a>(
    index: &VersionIndex,
    edges: &'a [Edge],
) -> Result<HashSet<&'a str>, String> {
    let mut stored = HashSet::new();
    for edge in edges.iter().filter(|e| e.kind == "version-parent") {
        let Some(parent) = index
            .versions
            .get(&edge.from)
            .and_then(|facts| facts.parent.as_deref())
        else {
            continue;
        };
        if let Some(to) = edge.to.as_deref()
            && ExactRef::parse(to)?.member.is_some()
        {
            continue;
        }
        if edge.to.as_deref() != Some(parent) {
            return Err(format!(
                "Eagle INVALID_INDEX: stored version-parent from {} points to {}, not the declared parent {parent}",
                edge.from,
                edge.to.as_deref().unwrap_or("<terminal>")
            ));
        }
        stored.insert(edge.from.as_str());
    }
    Ok(stored)
}

fn check_parent_cycles(index: &VersionIndex) -> Result<(), String> {
    // All parent endpoints have been checked. Visit each link at most once.
    let mut done = HashSet::new();
    for start in index.versions.keys() {
        let mut path = HashSet::new();
        let mut node = Some(start.as_str());
        while let Some(at) = node {
            if done.contains(at) {
                break;
            }
            if !path.insert(at) {
                return Err(format!("Eagle INVALID_INDEX: version-parent cycle at {at}"));
            }
            node = index.versions[at].parent.as_deref();
        }
        done.extend(path);
    }
    Ok(())
}

#[derive(Default)]
struct OriginalSlots<'a> {
    bindings: HashMap<String, &'a Value>,
    single: HashSet<String>,
    origins: HashMap<RegisteredIdentity<'a>, String>,
}

#[derive(PartialEq, Eq, Hash)]
struct RegisteredIdentity<'a> {
    object_id: &'a str,
    registration_key: &'a str,
    digest: &'a str,
}

impl<'a> RegisteredIdentity<'a> {
    fn read(file: &'a Value) -> Result<Self, String> {
        Ok(Self {
            object_id: required(file, "objectId")?,
            registration_key: required(file, "registrationKey")?,
            digest: required(file, "sha256")?,
        })
    }
}

impl<'a> OriginalSlots<'a> {
    fn index_resource(&mut self, resource: &'a Value) -> Result<(), String> {
        for v in array(resource, "versions") {
            let members = array(v, "members");
            if array(v, "pack")
                .iter()
                .any(|alias| alias.get("originRef").is_some())
            {
                return Err(
                    "Eagle INVALID_INDEX: frozen alias cannot also declare an originRef".into(),
                );
            }
            if let Some(file) = v.get("file") {
                self.bind(file, members.is_empty() && array(v, "pack").is_empty())?;
            }
            for m in members {
                self.bind(m, false)?;
            }
        }
        Ok(())
    }

    fn bind(&mut self, file: &'a Value, single: bool) -> Result<(), String> {
        let endpoint = canonical_ref(required(file, "ref")?)?;
        let origin = canonical_ref(required(file, "originRef")?)?;
        let identity = RegisteredIdentity::read(file)?;
        let known = self
            .origins
            .entry(identity)
            .or_insert_with(|| origin.clone());
        if *known != origin {
            return Err(format!(
                "Eagle INVALID_OBJECT: {endpoint} declares originRef {origin}, but the same registered original declares {known}"
            ));
        }
        if single {
            self.single.insert(endpoint.clone());
        }
        self.bindings.insert(endpoint, file);
        Ok(())
    }

    fn verified_origins(
        &self,
        lineages: &HashMap<String, &str>,
    ) -> Result<HashMap<String, String>, String> {
        let mut reused = HashMap::new();
        for (endpoint, file) in &self.bindings {
            let origin = canonical_ref(required(file, "originRef")?)?;
            if &origin == endpoint {
                continue;
            }
            let requested = self.check_reuse(endpoint, &origin, file, lineages)?;
            if requested.member.is_none() {
                reused.insert(format!("{endpoint}/main"), format!("{origin}/main"));
                // A multi-file version is not another name for its primary file.
                if !(self.single.contains(endpoint) && self.single.contains(&origin)) {
                    continue;
                }
            }
            reused.insert(endpoint.clone(), origin);
        }
        Ok(reused)
    }

    fn check_reuse<'s>(
        &self,
        endpoint: &'s str,
        origin: &str,
        file: &Value,
        lineages: &HashMap<String, &str>,
    ) -> Result<ExactRef<'s>, String> {
        let target = self.bindings.get(origin).ok_or_else(|| {
            format!("Eagle INVALID_OBJECT: missing originRef {origin} for {endpoint}")
        })?;
        let requested = ExactRef::parse(endpoint)?;
        let source = ExactRef::parse(origin)?;
        if !same_slot(requested, source, lineages) || !is_original(target, origin, file)? {
            return Err(format!(
                "Eagle INVALID_OBJECT: {endpoint}.originRef disagrees with the registered original at {origin}"
            ));
        }
        Ok(requested)
    }
}

fn same_slot(
    requested: ExactRef<'_>,
    origin: ExactRef<'_>,
    lineages: &HashMap<String, &str>,
) -> bool {
    requested.member == origin.member
        && lineages.get(&requested.version_ref()) == lineages.get(&origin.version_ref())
}

fn is_original(target: &Value, origin: &str, file: &Value) -> Result<bool, String> {
    Ok(canonical_ref(required(target, "originRef")?)? == origin
        && [
            "objectId",
            "itemId",
            "sha256",
            "registrationKey",
            "filename",
        ]
        .iter()
        .all(|key| target.get(key) == file.get(key)))
}
