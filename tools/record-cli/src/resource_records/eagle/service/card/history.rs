//! Historical display evidence for business display updates.
use super::*;

pub(super) fn require_receipt_plan(manifest: &Value, id: &str) -> Result<(), String> {
    let refs = card_references(manifest, id)?;
    let referenced = ["receipts", "corrections"].iter().any(|key| {
        manifest[*key]
            .as_object()
            .into_iter()
            .flat_map(|rows| rows.values())
            .any(|receipt| receipt_references(receipt, id, &refs))
    });
    if referenced && !manifest["cardPlans"].get(id).is_some_and(Value::is_object) {
        return Err("Eagle DISPLAY_CONFLICT: historical receipt has no display plan".into());
    }
    Ok(())
}

fn card_references(manifest: &Value, id: &str) -> Result<HashSet<String>, String> {
    let mut refs = HashSet::new();
    for resource in resources(manifest)? {
        for version in projection::array(resource, "versions") {
            if version
                .get("file")
                .into_iter()
                .chain(projection::array(version, "members"))
                .any(|file| file["objectId"] == id)
            {
                refs.insert(format!(
                    "{}@{}",
                    projection::required(resource, "id")?,
                    projection::required(version, "id")?
                ));
            }
        }
    }
    Ok(refs)
}

fn receipt_references(receipt: &Value, id: &str, refs: &HashSet<String>) -> bool {
    match receipt["cardIds"].as_array() {
        Some(ids) if ids.iter().all(Value::is_string) => ids.iter().any(|value| value == id),
        _ => receipt["summary"]["ref"]
            .as_str()
            .is_some_and(|reference| refs.contains(reference)),
    }
}
