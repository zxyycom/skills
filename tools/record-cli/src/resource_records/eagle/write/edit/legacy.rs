//! Only a stored whole-version edge establishes ancestry in a legacy index.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn recover_parents(m: &mut Value) -> Result<(), String> {
    let mut parents = BTreeMap::new();
    let mut lineage_parents = BTreeMap::new();
    for edge in array(m, "relations")
        .iter()
        .filter(|e| e["type"] == "version-parent" && e["terminal"] != true)
    {
        let Some((child, parent)) = legacy_edge(m, edge)? else {
            continue;
        };
        insert_parent(
            &mut parents,
            child.to_string(),
            parent.to_string(),
            "Eagle MIGRATION_REQUIRED: ambiguous legacy direct predecessor",
        )?;
        if child.resource != parent.resource {
            insert_parent(
                &mut lineage_parents,
                child.resource.into(),
                parent.resource.into(),
                "Eagle MIGRATION_REQUIRED: ambiguous legacy resource lineage",
            )?;
        }
    }
    install_parents(m, parents)?;
    migrate_lineages(m, &lineage_parents)
}

fn install_parents(m: &mut Value, parents: BTreeMap<String, String>) -> Result<(), String> {
    for (child, parent) in parents {
        let r = ExactRef::parse(&child)?;
        version_mut(resource_mut(m, r.resource)?, r.version, false)?["parent"] = json!(parent);
    }
    Ok(())
}

fn insert_parent(
    map: &mut BTreeMap<String, String>,
    child: String,
    parent: String,
    conflict: &str,
) -> Result<(), String> {
    if map.get(&child).is_some_and(|previous| previous != &parent) {
        return Err(conflict.into());
    }
    map.insert(child, parent);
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

fn migrate_lineages(
    m: &mut Value,
    lineage_parents: &BTreeMap<String, String>,
) -> Result<(), String> {
    // A v1 record has no marker proving which side of a cross-ID lineage is current.
    for id in lineage_parents.keys().chain(lineage_parents.values()) {
        if let Some(map) = m["currentByLineage"].as_object_mut() {
            map.shift_remove(id);
        }
    }
    for r in mutable_array(m, "resources")? {
        let mut root = required(r, "id")?.to_owned();
        let mut seen = BTreeSet::new();
        while let Some(parent) = lineage_parents.get(&root) {
            if !seen.insert(root) {
                return Err("Eagle MIGRATION_REQUIRED: cyclic legacy ID lineage".into());
            }
            root = parent.clone();
        }
        if r.get("lineageId").is_some() {
            r["lineageId"] = json!(root);
        }
    }
    Ok(())
}

pub(in crate::resource_records::eagle::write) fn baseline(raw: &Value) -> Result<Value, String> {
    if raw["schemaVersion"] == 2 {
        return Ok(raw.clone());
    }
    if raw["schemaVersion"] != 1 {
        return Err("Eagle INVALID_INDEX: unsupported schema".into());
    }
    let mut manifest = raw.clone();
    let mut currents = json!({});
    let mut high = 0;
    for record in mutable_array(&mut manifest, "resources")? {
        let id = required(record, "id")?.to_owned();
        high = high.max(crate::resource_records::eagle::index::decimal_id(&id)?.unwrap_or(0));
        migrate_versions(record, &id, &mut currents)?;
    }
    manifest["schemaVersion"] = json!(2);
    manifest["idHighWater"] = json!(high);
    manifest["currentByLineage"] = currents;
    recover_parents(&mut manifest)?;
    manifest["receipts"] = json!({});
    manifest["cardPlans"] = json!({});
    Ok(manifest)
}

fn migrate_versions(record: &mut Value, id: &str, currents: &mut Value) -> Result<(), String> {
    let values = super::successor::snapshot(record);
    if let Some(versions) = record
        .get_mut("versions")
        .and_then(Value::as_array_mut)
        .filter(|v| !v.is_empty())
    {
        if versions.len() == 1 {
            currents[id] = json!(format!("{}@{}", id, required(&versions[0], "id")?));
        }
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
