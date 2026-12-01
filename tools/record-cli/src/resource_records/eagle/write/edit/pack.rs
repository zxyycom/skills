//! Frozen pack creation and exact-object targets.

use super::*;

pub(super) fn create_pack<'a>(
    manifest: &mut Value,
    reference: &str,
    title: Option<&str>,
    members: impl Iterator<Item = (&'a str, &'a str)>,
) -> Result<(), String> {
    let reference = ExactRef::parse(reference)?;
    if reference.member.is_some() {
        return Err("Eagle INVALID_REFERENCE: pack creation requires a version reference".into());
    }
    let members = members
        .map(|(id, target)| freeze_member(manifest, id, target))
        .collect::<Result<Vec<_>, _>>()?;
    if members.is_empty() {
        return Err("Eagle INVALID_REFERENCE: empty pack".into());
    }
    let (resource, _) = definition_resource(manifest, reference.resource, title)?;
    if resource["kind"] == "collection" {
        return Err("Eagle UNSUPPORTED: collections cannot own packs".into());
    }
    let existing = array(resource, "versions")
        .iter()
        .find(|v| v["id"] == reference.version);
    if let Some(version) = existing {
        if same_alias_only_version(version, &members) {
            return Ok(());
        }
        return Err("Eagle PRECONDITION_FAILED: existing pack or version cannot be changed".into());
    }
    mutable_array(resource, "versions")?.push(json!({"id":reference.version, "pack":members}));
    Ok(())
}

fn freeze_member(manifest: &Value, id: &str, target: &str) -> Result<Value, String> {
    if id == "main" {
        return Err("Eagle INVALID_REFERENCE: main is reserved".into());
    }
    let file = exact_file(manifest, target)?;
    let reference = ExactRef::parse(target)?;
    Ok(json!({
        "id":id, "target":storage_ref(&reference.to_string()), "sha256":required(file,"sha256")?
    }))
}

fn same_alias_only_version(version: &Value, members: &[Value]) -> bool {
    version.get("file").is_none()
        && array(version, "members").is_empty()
        && same_pack(array(version, "pack"), members)
}

fn same_pack(old: &[Value], new: &[Value]) -> bool {
    old.len() == new.len()
        && old.iter().zip(new).all(|(a, b)| {
            a["id"] == b["id"] && a["sha256"] == b["sha256"] && pack_target(a) == pack_target(b)
        })
}

fn pack_target(member: &Value) -> Option<ExactRef<'_>> {
    ExactRef::parse(member["target"].as_str()?).ok()
}

pub(in crate::resource_records::eagle::write) fn pack_targets<'a>(
    manifest: &'a Value,
    text: &str,
) -> Result<Vec<&'a Value>, String> {
    let reference = ExactRef::parse(text)?;
    let v = version(manifest, &reference)?;
    let pack = v["pack"]
        .as_array()
        .ok_or("Eagle INVALID_REFERENCE: not a frozen pack")?;
    pack.iter()
        .map(|alias| {
            let file = exact_file(manifest, required(alias, "target")?)?;
            if file["sha256"] != alias["sha256"] {
                return Err("Eagle PRECONDITION_FAILED: pack target fingerprint changed".into());
            }
            Ok(file)
        })
        .collect()
}
