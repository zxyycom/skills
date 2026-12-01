//! Version snapshots, exact original bindings and lineage allocation in one manifest.
use super::*;
use crate::resource_records::batch::Metadata;
use crate::resource_records::eagle::index::decimal_id as number;
use crate::resource_records::eagle::write::Registration;

const FIELDS: [&str; 5] = ["title", "tags", "collections", "uses", "body"];

pub(super) fn snapshot(resource: &Value) -> Value {
    FIELDS
        .into_iter()
        .map(|key| (key.to_owned(), metadata_value(resource, key)))
        .collect()
}

fn mirror(resource: &mut Value, values: &Value) {
    for key in FIELDS {
        resource[key] = values[key].clone();
    }
}

pub(super) fn bind_origins(version: &mut Value) -> Result<(), String> {
    if let Some(file) = version.get_mut("file") {
        origin(file)?;
    }
    for file in version
        .get_mut("members")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        origin(file)?;
    }
    Ok(())
}

fn origin(file: &mut Value) -> Result<(), String> {
    if file.get("originRef").is_none() {
        file["originRef"] = json!(storage_ref(&canonical_ref(required(file, "ref")?)?));
    }
    Ok(())
}

pub(in crate::resource_records::eagle::write) fn receipt_key(op: &Operation) -> Option<&str> {
    match op {
        Operation::RegisterAuto { request_id, .. } | Operation::Successor { request_id, .. } => {
            Some(request_id)
        }
        _ => None,
    }
}

pub(super) fn apply(
    m: &mut Value,
    focus: Option<&str>,
    op: &Operation,
    source: Option<(&Path, &str)>,
) -> Result<Option<Registration>, String> {
    let Some(text) = focus else {
        if let Operation::MetadataUpdate { id, expected, set } = op {
            correct_fields(resource_mut(m, id)?, id, expected, set)?;
            return Ok(None);
        }
        return apply_existing(m, op, source);
    };
    let r = ExactRef::parse(text)?;
    match op {
        Operation::Successor {
            successor_of,
            set,
            make_current,
            replace_member,
            request_id,
            ..
        } => Successor {
            from: ExactRef::parse(successor_of)?,
            to: r,
            set,
            activate: *make_current,
            member: replace_member.as_deref(),
            request_id,
        }
        .apply(m, source),
        Operation::MetadataUpdateRef { expected, set, .. }
        | Operation::MetadataUpdate { expected, set, .. } => {
            correct_version(m, r, text, expected, set)?;
            Ok(None)
        }
        _ => define_version(m, r, op, source),
    }
}

fn correct_version(
    m: &mut Value,
    r: ExactRef<'_>,
    text: &str,
    expected: &Metadata,
    set: &Metadata,
) -> Result<(), String> {
    version(m, &r)?;
    let lineage = required(target::base_record(m, r.resource)?, "lineageId")?.to_owned();
    let current = m["currentByLineage"][&lineage] == text;
    let resource = resource_mut(m, r.resource)?;
    let mirror_snapshot = current || array(resource, "versions").len() == 1;
    let v = version_mut(resource, r.version, false)?;
    correct_fields(&mut v["snapshot"], text, expected, set)?;
    if mirror_snapshot {
        let values = v["snapshot"].clone();
        mirror(resource, &values);
    }
    Ok(())
}

fn define_version(
    m: &mut Value,
    r: ExactRef<'_>,
    op: &Operation,
    source: Option<(&Path, &str)>,
) -> Result<Option<Registration>, String> {
    let first = check_definition_slot(m, r, op)?;
    let reg = if let Operation::RegisterAuto { metadata, .. } = op {
        Some(register(
            m,
            &r.version_ref(),
            source.ok_or("Eagle INVALID_SOURCE: missing file")?,
            metadata,
        )?)
    } else {
        apply_existing(m, op, source)?
    };
    finish_definition(m, r, first)?;
    Ok(reg)
}

fn check_definition_slot(m: &Value, r: ExactRef<'_>, op: &Operation) -> Result<bool, String> {
    let first = !resources(m)?
        .iter()
        .any(|record| record["id"] == r.resource && !array(record, "versions").is_empty());
    if !first
        && matches!(
            op,
            Operation::Register { .. } | Operation::PackCreate { .. }
        )
    {
        check_lineage_slot(m, r)?;
    }
    Ok(first)
}

fn check_lineage_slot(m: &Value, r: ExactRef<'_>) -> Result<(), String> {
    if find_version(m, r)?.is_some() {
        return Ok(());
    }
    let lineage = required(target::base_record(m, r.resource)?, "lineageId")?;
    if resources(m)?
        .iter()
        .filter(|record| record["lineageId"] == lineage)
        .flat_map(|record| array(record, "versions"))
        .any(|v| v["id"] == r.version)
    {
        return Err(format!(
            "Eagle VERSION_CONFLICT: {} already used in this lineage",
            r.version
        ));
    }
    Ok(())
}

fn finish_definition(m: &mut Value, r: ExactRef<'_>, first: bool) -> Result<(), String> {
    let resource = resource_mut(m, r.resource)?;
    if resource["lineageId"].is_null() {
        resource["lineageId"] = json!(r.resource);
    }
    let lineage = required(resource, "lineageId")?.to_owned();
    let values = snapshot(resource);
    let v = version_mut(resource, r.version, false)?;
    if v.get("snapshot").is_none() {
        v["snapshot"] = values;
        v["parent"] = Value::Null;
    }
    bind_origins(v)?;
    if first {
        m["currentByLineage"][lineage] = json!(r.version_ref());
    }
    reserve(m, r.resource)
}

fn reserve(m: &mut Value, id: &str) -> Result<(), String> {
    let high = m["idHighWater"]
        .as_u64()
        .ok_or("Eagle INVALID_INDEX: idHighWater")?;
    m["idHighWater"] = json!(high.max(number(id)?.unwrap_or(0)));
    Ok(())
}

fn overlay(values: &mut Value, set: &Value) {
    for (k, v) in set.as_object().into_iter().flatten() {
        values[k] = v.clone();
    }
}

fn correct_fields(
    target: &mut Value,
    identity: &str,
    expected: &Metadata,
    set: &Metadata,
) -> Result<(), String> {
    for (key, value) in to_value(expected)?.as_object().into_iter().flatten() {
        if metadata_value(target, key) != *value {
            return Err(format!("Eagle PRECONDITION_FAILED: {identity}.{key}"));
        }
    }
    overlay(target, &to_value(set)?);
    Ok(())
}

struct Successor<'a> {
    from: ExactRef<'a>,
    to: ExactRef<'a>,
    set: &'a Metadata,
    activate: bool,
    member: Option<&'a str>,
    request_id: &'a str,
}

impl Successor<'_> {
    fn apply(
        &self,
        m: &mut Value,
        source: Option<(&Path, &str)>,
    ) -> Result<Option<Registration>, String> {
        let lineage =
            required(target::base_record(m, self.from.resource)?, "lineageId")?.to_owned();
        let mut v = fork_version(version(m, &self.from)?, self.from, self.to, self.set)?;
        let reg = match source {
            None if self.member.is_none() => None,
            None => return Err("Eagle INVALID_SOURCE: replace_member requires a source".into()),
            Some(source) => Some(replace(&mut v, self, source)?),
        };
        self.install(m, &lineage, v)?;
        Ok(reg)
    }

    fn install(&self, m: &mut Value, lineage: &str, v: Value) -> Result<(), String> {
        let to = self.to;
        let new_id = to.resource != self.from.resource;
        if new_id {
            mutable_array(m, "resources")?
                .push(json!({"id":to.resource,"lineageId":lineage,"versions":[]}));
        }
        let record = resource_mut(m, to.resource)?;
        if new_id || self.activate {
            mirror(record, &v["snapshot"]);
        }
        mutable_array(record, "versions")?.push(v);
        if self.activate {
            m["currentByLineage"][lineage] = json!(to.version_ref());
        }
        reserve(m, to.resource)
    }
}

fn fork_version(
    parent: &Value,
    from: ExactRef<'_>,
    to: ExactRef<'_>,
    set: &Metadata,
) -> Result<Value, String> {
    let mut v = parent.clone();
    v.as_object_mut()
        .ok_or("Eagle INVALID_INDEX: version")?
        .shift_remove("snapshotBasis");
    overlay(&mut v["snapshot"], &to_value(set)?);
    v["id"] = json!(to.version);
    v["parent"] = json!(from.version_ref());
    if let Some(file) = v.get_mut("file") {
        file["ref"] = json!(to.version_ref());
    }
    for file in v
        .get_mut("members")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        file["ref"] = json!(storage_ref(
            &to.with_member(required(file, "id")?).to_string()
        ));
    }
    Ok(v)
}

fn replace(
    v: &mut Value,
    change: &Successor<'_>,
    (source, digest): (&Path, &str),
) -> Result<Registration, String> {
    if v.get("pack").is_some() {
        return Err("Eagle PRECONDITION_FAILED: recompile frozen members with pack-create".into());
    }
    let slot = replacement_slot(v, change.member)?;
    let file = file_at_version_mut(v, slot.as_deref())?
        .ok_or("Eagle INVALID_REFERENCE: unknown replacement member")?;
    let reference = canonical_ref(required(file, "ref")?)?;
    let filename = registration::source_filename(source, digest)?.to_owned();
    debug_assert_eq!(
        change.to.version_ref(),
        ExactRef::parse(&reference)?.version_ref()
    );
    let key = change.request_id.to_owned();
    let reg = Registration {
        reference: reference.clone(),
        key: key.clone(),
        sha256: digest.into(),
        source: source.into(),
        filename: filename.clone(),
        fresh: true,
        reuse: None,
        request_hash: None,
    };
    file["objectId"] = json!(super::super::PENDING_OBJECT);
    file["itemId"] = file["objectId"].clone();
    file["originRef"] = json!(storage_ref(&reference));
    file["sha256"] = json!(digest);
    file["filename"] = json!(filename);
    file["registrationKey"] = json!(key);
    Ok(reg)
}

fn replacement_slot(v: &Value, member: Option<&str>) -> Result<Option<String>, String> {
    let count = usize::from(v.get("file").is_some()) + array(v, "members").len();
    let slot = match member {
        Some(m) => Some(m.to_owned()),
        None if count == 1 && v.get("file").is_some() => None,
        None if count == 1 => Some(required(&array(v, "members")[0], "id")?.to_owned()),
        None => {
            return Err(
                "Eagle PRECONDITION_FAILED: replace_member must identify one original".into(),
            );
        }
    };
    Ok(slot)
}
