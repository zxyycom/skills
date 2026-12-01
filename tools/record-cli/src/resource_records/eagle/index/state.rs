//! Durable allocator and recovery collections of the versioned manifest.
use super::*;

/// Without a known lineage head the imported legacy versions remain
/// indeterminate. A successor created without selecting it is known inactive.
pub(in crate::resource_records::eagle) fn version_current(
    head: Option<&Value>,
    version: &Value,
    endpoint: &str,
) -> Option<bool> {
    head.map(|v| v == endpoint).or_else(|| {
        (version["parent"].is_string() && version.get("snapshotBasis").is_none()).then_some(false)
    })
}

pub(in crate::resource_records::eagle) fn decimal_id(id: &str) -> Result<Option<u64>, String> {
    if id.is_empty() || id.starts_with('0') || !id.bytes().all(|c| c.is_ascii_digit()) {
        return Ok(None);
    }
    id.parse()
        .map(Some)
        .map_err(|_| format!("Eagle ID_EXHAUSTED: decimal ID exceeds supported range: {id}"))
}

pub(super) fn validate(m: &Value) -> Result<(), String> {
    let high = m["idHighWater"]
        .as_u64()
        .ok_or("Eagle INVALID_INDEX: idHighWater")?;
    for key in ["currentByLineage", "receipts", "cardPlans"] {
        if !m[key].is_object() {
            return Err(format!("Eagle INVALID_INDEX: missing {key}"));
        }
    }
    for key in ["pendingImports", "corrections"] {
        if m.get(key).is_some_and(|v| !v.is_object()) {
            return Err(format!("Eagle INVALID_INDEX: malformed {key}"));
        }
    }
    let versions = published_versions(m, high)?;
    validate_pending(m)?;
    for receipt in m["receipts"]
        .as_object()
        .into_iter()
        .chain(m["corrections"].as_object())
        .flat_map(|v| v.values())
    {
        if !bound_receipt(receipt, &versions, &m["cardPlans"]) {
            return Err("Eagle INVALID_INDEX: invalid or unbound request receipt".into());
        }
    }
    Ok(())
}

fn published_versions(m: &Value, high: u64) -> Result<HashSet<String>, String> {
    let mut versions = HashSet::new();
    for r in projection::resources(m)? {
        let id = projection::required(r, "id")?;
        if decimal_id(id)?.is_some_and(|n| n > high) {
            return Err("Eagle INVALID_INDEX: numeric ID exceeds high-water mark".into());
        }
        for v in projection::array(r, "versions") {
            versions.insert(format!("{}@{}", id, projection::required(v, "id")?));
        }
        if projection::files(r).any(|f| f["objectId"] == write::PENDING_OBJECT) {
            return Err(
                "Eagle INVALID_INDEX: published manifest contains an unresolved object".into(),
            );
        }
    }
    Ok(versions)
}

fn validate_pending(m: &Value) -> Result<(), String> {
    for (key, p) in m["pendingImports"].as_object().into_iter().flatten() {
        if !hashes_valid(p, &["requestHash", "basis", "prior"])
            || !p["ref"]
                .as_str()
                .is_some_and(|s| crate::resource_records::projection::ExactRef::parse(s).is_ok())
            || !p["reservesId"].is_boolean()
            || m["receipts"].get(key).is_some()
        {
            return Err(
                "Eagle INVALID_INDEX: malformed or already completed pending import".into(),
            );
        }
    }
    Ok(())
}

fn hashes_valid(row: &Value, fields: &[&str]) -> bool {
    fields
        .iter()
        .all(|f| row[*f].as_str().is_some_and(valid_hash))
}

fn bound_receipt(receipt: &Value, versions: &HashSet<String>, cards: &Value) -> bool {
    hashes_valid(receipt, &["requestHash", "planDigest"])
        && receipt
            .get("cardPlanDigest")
            .is_none_or(|digest| digest.as_str().is_some_and(valid_hash))
        && receipt["summary"]["ref"]
            .as_str()
            .is_some_and(|s| versions.contains(s))
        && receipt["cardIds"].as_array().is_some_and(|ids| {
            ids.iter().all(|id| {
                id.as_str()
                    .is_some_and(|id| cards.get(id).is_some_and(Value::is_object))
            })
        })
}
