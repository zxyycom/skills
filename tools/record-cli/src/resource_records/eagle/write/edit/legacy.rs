//! Only a stored whole-version edge establishes ancestry in a legacy index.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn recover_parents(m: &mut Value) -> Result<(), String> {
    let history = collect_history(m)?;
    let ambiguous = expand_ambiguity(history.ambiguous_ids, &history.adjacency);
    let roots = lineage_roots(m, &history.id_parents, &ambiguous)?;
    for resource in mutable_array(m, "resources")? {
        let id = required(resource, "id")?.to_owned();
        if resource.get("lineageId").is_some() {
            resource["lineageId"] = json!(roots[&id]);
        }
    }
    install_parents(m, history.parents, &roots)
}

type Choices = BTreeMap<String, BTreeSet<String>>;

struct History {
    parents: Choices,
    id_parents: Choices,
    ambiguous_ids: BTreeSet<String>,
    adjacency: Choices,
}

fn collect_history(m: &Value) -> Result<History, String> {
    let mut parents = BTreeMap::new();
    let mut id_parents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut ambiguous = BTreeSet::new();
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for edge in array(m, "relations")
        .iter()
        .filter(|e| e["type"] == "version-parent" && e["terminal"] != true)
    {
        let Some((child, parent)) = legacy_edge(m, edge)? else {
            continue;
        };
        if child.resource != parent.resource {
            id_parents
                .entry(child.resource.into())
                .or_default()
                .insert(parent.resource.into());
            adjacency
                .entry(child.resource.into())
                .or_default()
                .insert(parent.resource.into());
            adjacency
                .entry(parent.resource.into())
                .or_default()
                .insert(child.resource.into());
        }
        let key = child.to_string();
        let choices = parents.entry(key).or_insert_with(BTreeSet::new);
        choices.insert(parent.to_string());
    }
    for (id, choices) in &id_parents {
        if choices.len() > 1 {
            ambiguous.insert(id.clone());
        }
    }
    Ok(History {
        parents,
        id_parents,
        ambiguous_ids: ambiguous,
        adjacency,
    })
}

fn expand_ambiguity(mut ambiguous: BTreeSet<String>, adjacency: &Choices) -> BTreeSet<String> {
    let mut pending: Vec<String> = ambiguous.iter().cloned().collect();
    while let Some(id) = pending.pop() {
        for neighbour in adjacency.get(&id).into_iter().flatten() {
            if ambiguous.insert(neighbour.clone()) {
                pending.push(neighbour.clone());
            }
        }
    }
    ambiguous
}

fn lineage_roots(
    m: &Value,
    id_parents: &Choices,
    ambiguous: &BTreeSet<String>,
) -> Result<BTreeMap<String, String>, String> {
    let mut roots = BTreeMap::new();
    for resource in resources(m)? {
        let id = required(resource, "id")?;
        let mut root = id.to_owned();
        let mut seen = BTreeSet::new();
        while !ambiguous.contains(&root) {
            let Some(next) = id_parents.get(&root).and_then(|p| p.first()) else {
                break;
            };
            if !seen.insert(root.clone()) {
                return Err(format!(
                    "Eagle MIGRATION_REQUIRED: cyclic legacy ID lineage at {root}"
                ));
            }
            root = next.clone();
        }
        roots.insert(id.to_owned(), root);
    }
    Ok(roots)
}

fn install_parents(
    m: &mut Value,
    parents: BTreeMap<String, BTreeSet<String>>,
    roots: &BTreeMap<String, String>,
) -> Result<(), String> {
    for (child, choices) in parents {
        if choices.len() != 1 {
            continue;
        }
        let parent = choices.first().expect("exactly one parent");
        let child = ExactRef::parse(&child)?;
        if roots[child.resource] == roots[ExactRef::parse(parent)?.resource] {
            version_mut(resource_mut(m, child.resource)?, child.version, false)?["parent"] =
                json!(parent);
        }
    }
    Ok(())
}

fn legacy_edge<'a>(
    m: &Value,
    edge: &'a Value,
) -> Result<Option<(ExactRef<'a>, ExactRef<'a>)>, String> {
    let child = ExactRef::parse(required(edge, "from")?)?;
    let parent = ExactRef::parse(required(edge, "to")?)?;
    if child.member.is_some() || parent.member.is_some() {
        return Ok(None);
    }
    version(m, &child)?;
    version(m, &parent)?;
    Ok(Some((child, parent)))
}

pub(in crate::resource_records::eagle) fn baseline(raw: &Value) -> Result<Value, String> {
    if raw["schemaVersion"] == 2 {
        return Ok(raw.clone());
    }
    if raw["schemaVersion"] != 1 {
        return Err("Eagle INVALID_INDEX: unsupported schema".into());
    }
    let mut manifest = raw.clone();
    let mut high = 0;
    for record in mutable_array(&mut manifest, "resources")? {
        let id = required(record, "id")?.to_owned();
        high = high.max(crate::resource_records::eagle::index::decimal_id(&id)?.unwrap_or(0));
        migrate_versions(record, &id)?;
    }
    manifest["schemaVersion"] = json!(2);
    manifest["idHighWater"] = json!(high);
    // v1 does not attest activation, even when only one version exists.
    manifest["currentByLineage"] = json!({});
    recover_parents(&mut manifest)?;
    manifest["receipts"] = json!({});
    manifest["cardPlans"] = json!({});
    Ok(manifest)
}

fn migrate_versions(record: &mut Value, id: &str) -> Result<(), String> {
    let values = super::successor::snapshot(record);
    if let Some(versions) = record
        .get_mut("versions")
        .and_then(Value::as_array_mut)
        .filter(|v| !v.is_empty())
    {
        for v in versions {
            v["snapshot"] = values.clone();
            v["snapshotBasis"] = json!("legacy-record");
            v["parent"] = Value::Null;
            super::successor::bind_origins(v)?;
        }
        record["lineageId"] = json!(id);
    }
    Ok(())
}
