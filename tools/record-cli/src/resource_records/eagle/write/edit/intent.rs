//! A durable guard only for request-keyed Adds. No version or number is
//! published here. A missing delayed Add receipt can never authorize a retry.
use super::super::*;

fn basis(mut m: Value) -> Result<String, String> {
    m.as_object_mut()
        .ok_or("Eagle INVALID_INDEX: manifest")?
        .shift_remove("pendingImports");
    digest_value(&m)
}

pub(in crate::resource_records::eagle::write) fn check<'a>(
    base: &'a Value,
    op: &Operation,
    hash: &str,
    focus: Option<&str>,
) -> Result<Option<&'a Value>, PrepareError> {
    let map = match base.get("pendingImports") {
        None => return Ok(None),
        Some(value) => value
            .as_object()
            .ok_or("Eagle INVALID_INDEX: pendingImports")?,
    };
    let own = super::receipt_key(op);
    for (key, p) in map {
        let r = ExactRef::parse(required(p, "ref")?)?;
        if Some(key.as_str()) == own {
            check_own_reservation(p, hash, focus, r)?;
        } else if clashes(base, op, focus, p, r)? {
            return Err(PrepareError::Rejected(format!(
                "Eagle PRECONDITION_FAILED: version reserved by a different IMPORT_UNCONFIRMED request at {r}"
            )));
        }
    }
    Ok(own.and_then(|k| map.get(k)))
}

fn check_own_reservation(
    p: &Value,
    hash: &str,
    focus: Option<&str>,
    r: ExactRef<'_>,
) -> Result<(), PrepareError> {
    if p["requestHash"] != hash {
        return Err(PrepareError::Rejected(
            "Eagle REQUEST_CONFLICT: an unconfirmed import used different parameters".into(),
        ));
    }
    if focus != Some(&r.version_ref()) {
        return Err(PrepareError::Unknown(
            "Eagle IMPORT_UNCONFIRMED: planned version changed; reconcile the registered original"
                .into(),
        ));
    }
    Ok(())
}

fn lineage(base: &Value, op: &Operation, result: ExactRef<'_>) -> Result<String, String> {
    let id = match op {
        Operation::Successor { successor_of, .. } => ExactRef::parse(successor_of)?.resource,
        _ => result.resource,
    };
    Ok(resources(base)?
        .iter()
        .find(|r| r["id"] == id)
        .and_then(|r| r["lineageId"].as_str())
        .unwrap_or(id)
        .into())
}

fn clashes(
    m: &Value,
    op: &Operation,
    focus: Option<&str>,
    p: &Value,
    pending: ExactRef<'_>,
) -> Result<bool, String> {
    let Some(focus) = focus else {
        return Ok(false);
    };
    let next = ExactRef::parse(focus)?;
    if next.version_ref() == pending.version_ref()
        || (p["reservesId"] == true && next.resource == pending.resource)
    {
        return Ok(true);
    }
    if super::find_version(m, next)?.is_some() {
        return Ok(false);
    }
    allocator_clash(m, op, next, p)
}

fn allocator_clash(
    m: &Value,
    op: &Operation,
    next: ExactRef<'_>,
    p: &Value,
) -> Result<bool, String> {
    let high = m["idHighWater"]
        .as_u64()
        .ok_or("Eagle INVALID_INDEX: allocator")?;
    let lineage_blocked = if let Some(prior) = p["versionLineage"].as_str() {
        lineage(m, op, next)? == prior
    } else {
        false
    };
    Ok(
        (p["autoNumber"] == true && index::decimal_id(next.resource)?.is_some_and(|n| n > high))
            || lineage_blocked,
    )
}

pub(in crate::resource_records::eagle::write) fn digest_prior<'a>(
    base: &Value,
    revision: &'a str,
    intent: Option<&'a Value>,
) -> Result<&'a str, String> {
    if let Some(p) = intent
        && p["basis"] == basis(base.clone())?
    {
        return required(p, "prior");
    }
    Ok(revision)
}

pub(in crate::resource_records::eagle::write) fn before_add(
    eagle: &Eagle,
    loaded: &Loaded,
    op: &Operation,
    plan: &Plan,
    reg: &Registration,
) -> Result<String, String> {
    let Some(id) = super::receipt_key(op) else {
        return Ok(loaded.revision.clone());
    };
    let mut m = super::baseline(&loaded.manifest)?;
    if m["pendingImports"].get(id).is_some() {
        return Err(
            "Eagle IMPORT_UNCONFIRMED: prior Add cannot be ruled out; reconcile without reimport"
                .into(),
        );
    }
    m["pendingImports"][id] = reservation(&m, op, reg, plan, &loaded.revision)?;
    let mut offered = None;
    eagle
        .publish(&loaded.revision, &m, &mut offered)
        .map_err(|e| e.to_string())?;
    offered.ok_or_else(|| "Eagle INDEX_REQUIRED: durable import requires a fixed index".into())
}

fn reservation(
    m: &Value,
    op: &Operation,
    reg: &Registration,
    plan: &Plan,
    prior: &str,
) -> Result<Value, String> {
    let slot = ExactRef::parse(&reg.reference)?;
    let reserves_id = !resources(m)?.iter().any(|r| r["id"] == slot.resource);
    let auto_number = matches!(op, Operation::RegisterAuto { .. })
        || matches!(op,Operation::Successor{target_id:Some(t),..} if t=="auto");
    let version_lineage = matches!(op, Operation::Successor { .. })
        .then(|| lineage(m, op, slot))
        .transpose()?;
    Ok(
        json!({"ref":reg.reference,"requestHash":plan.request_hash,"prior":prior,"basis":basis(m.clone())?,"reservesId":reserves_id,"autoNumber":auto_number,"versionLineage":version_lineage}),
    )
}

pub(in crate::resource_records::eagle::write) fn clear(m: &mut Value, op: &Operation) {
    if let Some(id) = super::receipt_key(op)
        && let Some(map) = m.get_mut("pendingImports").and_then(Value::as_object_mut)
    {
        map.shift_remove(id);
    }
    if m["pendingImports"]
        .as_object()
        .is_some_and(|v| v.is_empty())
    {
        m.as_object_mut()
            .expect("manifest")
            .shift_remove("pendingImports");
    }
}
