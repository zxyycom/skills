//! Collect exact, already-indexed originals required by an operation.
use crate::resource_records::{batch::Operation, eagle::write::edit, projection::ExactRef};
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) fn media_facts(
    manifest: &Value,
    op: &Operation,
    focus: Option<&str>,
    planned_imports: &BTreeSet<&str>,
) -> Result<Vec<(String, String)>, String> {
    let focus = focus.ok_or("missing media verification focus")?;
    let row = edit::version(manifest, &ExactRef::parse(focus)?)?;
    let files = if row.get("pack").is_some() || matches!(op, Operation::PackCreate { .. }) {
        edit::pack_targets(manifest, focus)?
    } else {
        row.get("file")
            .into_iter()
            .chain(crate::resource_records::eagle::projection::array(
                row, "members",
            ))
            .collect()
    };
    Ok(files
        .into_iter()
        .filter_map(|file| {
            let id = file["objectId"].as_str()?;
            // New imports are verified independently and must not be read as existing originals.
            (!file["registrationKey"]
                .as_str()
                .is_some_and(|key| planned_imports.contains(key)))
            .then(|| {
                (
                    id.to_owned(),
                    file["sha256"].as_str().unwrap_or_default().to_owned(),
                )
            })
        })
        .collect())
}
