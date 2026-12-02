//! Validate relation preconditions without writing Eagle files.

use super::*;

pub(super) fn edit_relation(manifest: &mut Value, operation: &Operation) -> Result<(), String> {
    match operation {
        Operation::RelationAdd {
            id,
            from,
            to,
            kind,
            role,
            order,
            terminal,
            evidence,
        } => {
            let fields = [
                ("id", json!(id)),
                ("from", json!(from)),
                ("to", json!(to)),
                ("type", json!(kind)),
                ("role", json!(role)),
                ("order", json!(order)),
                ("terminal", json!(terminal)),
                ("evidence", json!(evidence)),
            ]
            .into_iter()
            .filter(|(_, value)| !value.is_null())
            .map(|(key, value)| (key.into(), value))
            .collect();
            insert_relation(manifest, Value::Object(fields))
        }
        Operation::RelationUpdate { id, to, role } => {
            update_relation(manifest, id, to.as_deref(), role.as_deref())
        }
        Operation::RelationRemove { id } => {
            let i = editable_relation(manifest, id)?;
            mutable_array(manifest, "relations")?.remove(i);
            Ok(())
        }
        _ => Err("Eagle INVALID_OPERATION: not a relation edit".into()),
    }
}

fn relation_index(relations: &[Value], id: &str) -> Result<usize, String> {
    relations
        .iter()
        .position(|edge| edge["id"] == id)
        .ok_or_else(|| "Eagle PRECONDITION_FAILED: relation not found".into())
}

fn update_relation(
    manifest: &mut Value,
    id: &str,
    to: Option<&str>,
    role: Option<&str>,
) -> Result<(), String> {
    let i = editable_relation(manifest, id)?;
    let old = &manifest["relations"][i];
    let target = to
        .map(|target| updated_target(manifest, old, target))
        .transpose()?;
    if old["type"] == "input" && role.is_some_and(|role| role.trim().is_empty()) {
        return Err("Eagle INVALID_RELATION: input role must not be empty".into());
    }
    let edge = &mut manifest["relations"][i];
    if let Some(target) = target {
        edge["to"] = json!(target);
    }
    if let Some(role) = role {
        edge["role"] = json!(role);
    }
    Ok(())
}

fn updated_target(manifest: &Value, old: &Value, target: &str) -> Result<String, String> {
    if old["terminal"] == true && !target.trim().is_empty() {
        Ok(target.into())
    } else {
        checked_ref(manifest, target)
    }
}

fn editable_relation(manifest: &Value, id: &str) -> Result<usize, String> {
    let edges = array(manifest, "relations");
    let i = relation_index(edges, id)?;
    let edge = &edges[i];
    if edge["type"] == "version-parent" && edge["terminal"] != true {
        let child = ExactRef::parse(required(edge, "from")?)?;
        let parent = ExactRef::parse(required(edge, "to")?)?;
        if child.member.is_none() && parent.member.is_none() {
            return Err("Eagle PRECONDITION_FAILED: registered version parent is immutable".into());
        }
    }
    Ok(i)
}

fn insert_relation(manifest: &mut Value, mut edge: Value) -> Result<(), String> {
    let from = checked_ref(manifest, required(&edge, "from")?)?;
    let to = target_value(manifest, &edge, required(&edge, "to")?)?;
    edge["from"] = json!(from);
    edge["to"] = json!(to);
    check_parent_binding(manifest, &from, &edge)?;
    let relations = mutable_array(manifest, "relations")?;
    if let Some(existing) = relations.iter().find(|e| e["id"] == edge["id"]) {
        return check_existing(existing, &edge);
    }
    check_input_slot(relations, &edge)?;
    relations.push(edge);
    Ok(())
}

fn check_parent_binding(manifest: &Value, from: &str, edge: &Value) -> Result<(), String> {
    if edge["type"] == "version-parent" {
        let owned = &version(manifest, &ExactRef::parse(from)?)?["parent"];
        if !owned.is_null() {
            return Err(
                "Eagle PRECONDITION_FAILED: successor parent is fixed by registration".into(),
            );
        }
    }
    Ok(())
}

fn target_value(manifest: &Value, edge: &Value, target: &str) -> Result<String, String> {
    if edge["terminal"] != true {
        return checked_ref(manifest, target);
    }
    if !matches!(
        edge["type"].as_str(),
        Some("input" | "reference" | "evidence")
    ) || target.trim().is_empty()
    {
        return Err(
            "Eagle INVALID_RELATION: terminal input, reference or evidence required".into(),
        );
    }
    Ok(target.into())
}

fn check_existing(existing: &Value, candidate: &Value) -> Result<(), String> {
    let mut observed = existing.clone();
    observed["from"] = json!(relation_ref(required(existing, "from")?)?);
    if observed["terminal"] != true {
        observed["to"] = json!(relation_ref(required(existing, "to")?)?);
    }
    if observed == *candidate {
        return Ok(());
    }
    Err("Eagle PRECONDITION_FAILED: relation ID already in use".into())
}

fn check_input_slot(relations: &[Value], edge: &Value) -> Result<(), String> {
    let order = edge["order"].as_u64();
    if edge["type"] != "input" {
        return if order.is_some() {
            Err("Eagle INVALID_RELATION: only input has order".into())
        } else {
            Ok(())
        };
    }
    let Some(order) = order.filter(|&n| n > 0) else {
        return Err("Eagle INVALID_RELATION: input needs positive order and a role".into());
    };
    required(edge, "role")
        .map_err(|_| "Eagle INVALID_RELATION: input needs positive order and a role")?;
    require_free_order(relations, required(edge, "from")?, order)
}

fn require_free_order(relations: &[Value], from: &str, order: u64) -> Result<(), String> {
    let from = relation_ref(from)?;
    for existing in relations
        .iter()
        .filter(|e| e["type"] == "input" && e["order"].as_u64() == Some(order))
    {
        if relation_ref(required(existing, "from")?)? == from {
            return Err("Eagle PRECONDITION_FAILED: input order already in use".into());
        }
    }
    Ok(())
}

fn checked_ref(manifest: &Value, text: &str) -> Result<String, String> {
    let reference = ExactRef::parse(text)?;
    let v = version(manifest, &reference)?;
    if let Some(member) = reference.member {
        check_member(manifest, v, member, text)?;
    }
    Ok(storage_ref(&reference.to_string()))
}

fn relation_ref(text: &str) -> Result<String, String> {
    ExactRef::parse(text).map(|reference| storage_ref(&reference.to_string()))
}

fn check_member(manifest: &Value, version: &Value, member: &str, text: &str) -> Result<(), String> {
    if let Some(alias) = array(version, "pack").iter().find(|m| m["id"] == member) {
        let file = exact_file(manifest, required(alias, "target")?)?;
        if file["sha256"] != alias["sha256"] {
            return Err(
                "Eagle PRECONDITION_FAILED: frozen member target fingerprint changed".into(),
            );
        }
    } else if file_at_version(version, Some(member)).is_none() {
        return Err(format!("Eagle INVALID_REFERENCE: no direct file at {text}"));
    }
    Ok(())
}
