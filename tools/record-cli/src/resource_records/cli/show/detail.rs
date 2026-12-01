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
    let mut value = adapter.detail(snapshot, if markdown { id } else { target })?;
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
        let selected = reference.filter(|r| {
            snapshot
                .version_index
                .versions
                .contains_key(&r.version_ref())
        });
        value["references"] = exact_references(record, selected);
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

fn exact_references(record: &ProjectedRecord, selection: Option<ExactRef<'_>>) -> Value {
    let versions: Vec<_> = record
        .versions
        .iter()
        .filter(|version| selection.is_none_or(|r| r.version == version.id))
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
    let mut result = match reference.member {
        Some(id) => json!({"member":id}),
        None => json!({
            "version":version.id,"members":version.members.iter().map(|m| &m.id).collect::<Vec<_>>(),
        }),
    };
    if let Some(facts) = snapshot
        .version_index
        .versions
        .get(&reference.version_ref())
    {
        result["snapshot"] = json!(facts.snapshot);
        result["current"] = json!(facts.current);
        result["parent"] = json!(facts.parent);
        if facts.legacy_basis {
            result["snapshotBasis"] = json!("legacy-record");
        }
        if let Some(binding) = member.map(|m| &m.target) {
            use crate::resource_records::projection::MemberTarget;
            match binding {
                MemberTarget::Object(file) => result["sha256"] = json!(file.sha256),
                MemberTarget::Alias {
                    reference, sha256, ..
                } => {
                    result["target"] = json!(reference);
                    result["sha256"] = json!(sha256);
                }
            }
        } else if let Some(file) = if reference.member == Some("main") {
            version.file.as_ref()
        } else {
            version.single_file()
        } {
            result["sha256"] = json!(file.sha256);
        }
    }
    Ok(result)
}
