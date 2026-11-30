use super::Markdown;
use crate::resource_records::projection::{ExactRef, ProjectedRecord, ReadAdapter, Snapshot};
use serde_json::{Value, json};

pub(super) fn run(
    adapter: &dyn ReadAdapter,
    snapshot: &Snapshot,
    target: &str,
    markdown: bool,
) -> Result<Value, String> {
    let reference = target
        .contains('@')
        .then(|| ExactRef::parse(target))
        .transpose()?;
    let id = reference.map_or(target, |r| r.resource);
    let record = snapshot.record(id)?;
    let mut value = adapter.detail(snapshot, id)?;
    if !value.is_object() {
        return Err("adapter detail must be a JSON object".into());
    }
    attach_references(&mut value, snapshot, record, reference, markdown)?;
    value["ref"] = json!(reference.map_or_else(|| target.to_owned(), |r| r.to_string()));
    Ok(value)
}

fn attach_references(
    value: &mut Value,
    snapshot: &Snapshot,
    record: &ProjectedRecord,
    reference: Option<ExactRef<'_>>,
    markdown: bool,
) -> Result<(), String> {
    if let Some(reference) = reference {
        attach_selection(value, snapshot, reference, markdown)?;
    }
    if !markdown || value["freshness"] == "current" {
        value["references"] = exact_references(record);
    }
    Ok(())
}

fn attach_selection(
    value: &mut Value,
    snapshot: &Snapshot,
    reference: ExactRef<'_>,
    markdown: bool,
) -> Result<(), String> {
    if markdown {
        Markdown::attach_selection(value, reference)?;
    } else {
        value["selected"] = select_eagle(snapshot, reference)?;
    }
    value["selected"]["ref"] = json!(reference.to_string());
    Ok(())
}

fn exact_references(record: &ProjectedRecord) -> Value {
    let versions: Vec<_> = record
        .versions
        .iter()
        .map(|version| {
            let reference = ExactRef::for_version(record, version);
            let mut members: Vec<_> = version
                .members
                .iter()
                .map(|member| reference.with_member(&member.id).to_string())
                .collect();
            if version.has_synthetic_main() {
                members.insert(0, reference.with_member("main").to_string());
            }
            json!({"ref": reference.to_string(), "members": members})
        })
        .collect();
    json!(versions)
}

fn select_eagle(snapshot: &Snapshot, reference: ExactRef<'_>) -> Result<Value, String> {
    let (version, member) = reference.locate(snapshot)?;
    Ok(match member {
        None if reference.member == Some("main") => json!({"member":"main"}),
        None => json!({
            "version":version.id,"members":version.members.iter().map(|m| &m.id).collect::<Vec<_>>(),
        }),
        Some(member) => json!({"member":member.id}),
    })
}
