mod registration;
mod relations;
use crate::resource_records::{byte_copy::valid_sha256, projection::ExactRef};
use relations::Relations;

use super::{Metadata, Operation, PackMember, Request};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

pub(super) fn validate(request: &Request) -> Result<(), String> {
    nonempty(request.library_id(), "library_id")?;
    if let Some(root) = &request.path_root {
        relative(root, "path_root")?;
    }
    check_batch_shape(request)?;
    let mut definitions = Definitions::default();
    for (i, op) in request.operations.iter().enumerate() {
        definitions
            .insert(i, op)
            .map_err(|e| format!("operation {}: {e}", i + 1))?;
    }
    let mut changes = Changes::default();
    for (i, op) in request.operations.iter().enumerate() {
        changes
            .check(
                op,
                At {
                    index: i,
                    definitions: &definitions,
                },
            )
            .map_err(|e| format!("operation {}: {e}", i + 1))?;
    }
    Ok(())
}

fn check_batch_shape(request: &Request) -> Result<(), String> {
    match request.operations.as_slice() {
        [] => Err("operations must be a nonempty list".into()),
        [_] => Ok(()),
        batch
            if batch
                .iter()
                .any(|op| matches!(op, Operation::MetadataUpdateRef { .. })) =>
        {
            Err("exact metadata-update requires a single operation".into())
        }
        batch if batch.iter().any(Operation::needs_plan) && request.request_id.is_none() => {
            Err("multi-operation registration requires a batch request_id".into())
        }
        _ => Ok(()),
    }
}

fn nonempty(value: &str, field: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.contains('\0') {
        return Err(format!("{field} must be nonempty text"));
    }
    Ok(())
}

fn relative(value: &str, field: &str) -> Result<(), String> {
    nonempty(value, field)?;
    if value.starts_with(['/', '\\']) || value.contains(':') || Path::new(value).has_root() {
        return Err(format!("{field} must be a relative path"));
    }
    Ok(())
}

fn identifier(value: &str) -> bool {
    value
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn definition_ref(value: &str) -> Result<ExactRef<'_>, String> {
    let reference = ExactRef::parse(value)?;
    if !identifier(reference.resource)
        || !identifier(reference.version)
        || reference.member.is_some_and(|member| !identifier(member))
    {
        return Err(format!("invalid definition reference: {value}"));
    }
    Ok(reference)
}

impl Metadata {
    fn fields(&self) -> impl Iterator<Item = (&'static str, FieldValue<'_>)> {
        [
            ("title", self.title.as_deref().map(FieldValue::Text)),
            ("tags", self.tags.as_deref().map(FieldValue::List)),
            (
                "collections",
                self.collections.as_deref().map(FieldValue::List),
            ),
            ("uses", self.uses.as_deref().map(FieldValue::List)),
            ("body", self.body.as_deref().map(FieldValue::Text)),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.map(|v| (name, v)))
    }

    fn validate(&self) -> Result<(), String> {
        if let Some(title) = &self.title {
            nonempty(title, "title")?;
        }
        for (field, values) in [
            ("tags", &self.tags),
            ("collections", &self.collections),
            ("uses", &self.uses),
        ] {
            if let Some(values) = values {
                let mut seen = HashSet::new();
                for value in values {
                    nonempty(value, field)?;
                    if !seen.insert(value) {
                        return Err(format!("{field} has duplicate values"));
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(PartialEq, Eq)]
enum FieldValue<'a> {
    Text(&'a str),
    List(&'a [String]),
}

#[derive(Default)]
struct Definitions<'a> {
    exact: HashMap<ExactRef<'a>, usize>,
    registrations: HashMap<&'a str, usize>,
    file_versions: HashSet<ExactRef<'a>>,
    packs: HashMap<ExactRef<'a>, &'a [PackMember]>,
}

impl<'a> Definitions<'a> {
    fn insert(&mut self, index: usize, op: &'a Operation) -> Result<(), String> {
        let Some(value) = op.definition() else {
            return Ok(());
        };
        let r = definition_ref(value)?;
        let base = r.whole();
        if self.exact.insert(r, index).is_some() {
            return Err(format!("duplicate definition: {value}"));
        }
        match op {
            Operation::Register { .. } => {
                if r.member == Some("main") {
                    return Err("register a primary file with its canonical reference, without a member suffix".into());
                }
                if self.packs.contains_key(&base) {
                    return Err(format!("conflicting pack and registration: {base}"));
                }
                self.file_versions.insert(base);
                self.registrations.entry(r.resource).or_insert(index);
            }
            Operation::PackCreate { members, .. } => {
                if r.member.is_some() {
                    return Err("pack requires a version reference".into());
                }
                if self.file_versions.contains(&base) {
                    return Err(format!("conflicting pack and registration: {base}"));
                }
                self.packs.insert(base, members);
                self.registrations.entry(r.resource).or_insert(index);
            }
            _ => unreachable!("only registration and pack define a reference"),
        }
        Ok(())
    }

    fn before(&self, r: ExactRef<'_>, index: usize, pack_target: bool) -> Result<(), String> {
        let base = r.whole();
        if self.exact.get(&r).is_some_and(|i| *i >= index)
            || (r.member.is_some() && self.exact.get(&base).is_some_and(|i| *i >= index))
        {
            return Err(format!("forward reference: {r}"));
        }
        if let Some(members) = self.packs.get(&base) {
            if pack_target {
                return Err(format!("nested pack target: {r}"));
            }
            if r.member
                .is_some_and(|member| !members.iter().any(|m| m.id == member))
            {
                return Err(format!("unknown pack member: {r}"));
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Changes<'a> {
    fields: HashMap<(&'a str, &'static str), FieldValue<'a>>,
    relations: Relations<'a>,
}

#[derive(Clone, Copy)]
struct At<'a, 'd> {
    index: usize,
    definitions: &'a Definitions<'d>,
}

impl At<'_, '_> {
    fn reference(self, value: &str, pack_target: bool) -> Result<(), String> {
        self.check_reference(ExactRef::parse(value)?, pack_target)
    }

    fn check_reference(self, reference: ExactRef<'_>, pack_target: bool) -> Result<(), String> {
        self.definitions.before(reference, self.index, pack_target)
    }

    fn resource(self, id: &str) -> Result<(), String> {
        if self
            .definitions
            .registrations
            .get(id)
            .is_some_and(|n| *n >= self.index)
        {
            return Err(format!(
                "forward reference: metadata update precedes first registration of {id}"
            ));
        }
        Ok(())
    }
}

impl<'a> Changes<'a> {
    fn check(&mut self, op: &'a Operation, at: At<'_, '_>) -> Result<(), String> {
        match op {
            Operation::Register { .. }
            | Operation::RegisterAuto { .. }
            | Operation::Successor { .. } => registration::check(op),
            Operation::MetadataUpdateRef {
                reference,
                expected,
                set,
            } => {
                let r = version_reference(reference)?;
                self.metadata(r.resource, expected, set, at)
            }
            Operation::PackCreate { title, members, .. } => {
                if let Some(title) = title {
                    nonempty(title, "title")?;
                }
                check_pack(members, at)
            }
            Operation::MetadataUpdate { id, expected, set } => self.metadata(id, expected, set, at),
            Operation::RelationAdd { .. } => self.relations.add(op, at),
            Operation::RelationUpdate { id, to, role } => {
                self.relations
                    .update(id, to.as_deref(), role.as_deref(), at)
            }
            Operation::RelationRemove { id } => self.relations.remove(id),
        }
    }

    fn metadata(
        &mut self,
        id: &'a str,
        expected: &'a Metadata,
        set: &'a Metadata,
        at: At<'_, '_>,
    ) -> Result<(), String> {
        if !identifier(id) {
            return Err("invalid resource id".into());
        }
        at.resource(id)?;
        expected.validate()?;
        set.validate()?;
        if set.fields().next().is_none()
            || !expected
                .fields()
                .map(|(k, _)| k)
                .eq(set.fields().map(|(k, _)| k))
        {
            return Err("expected and set must name the same nonempty fields".into());
        }
        for ((field, old), (_, new)) in expected.fields().zip(set.fields()) {
            if self.fields.get(&(id, field)).is_some_and(|v| *v != old) {
                return Err(format!(
                    "conflicting metadata expectations for {id}.{field}"
                ));
            }
            self.fields.insert((id, field), new);
        }
        Ok(())
    }
}

fn registration_fields(source: &str, digest: Option<&str>) -> Result<(), String> {
    relative(source, "source")?;
    if source.split(['/', '\\']).any(|part| part == "..") {
        return Err("source must stay beneath path_root; parent segments are not supported".into());
    }
    if digest.is_some_and(|s| !valid_sha256(s)) {
        return Err("expected_sha256 must be 64 lowercase hexadecimal characters".into());
    }
    Ok(())
}

fn version_reference(text: &str) -> Result<ExactRef<'_>, String> {
    let r = definition_ref(text)?;
    if r.member.is_some() {
        return Err("expected a whole exact version reference, not a member".into());
    }
    Ok(r)
}

fn check_pack(members: &[PackMember], at: At<'_, '_>) -> Result<(), String> {
    if members.is_empty() {
        return Err("members must be nonempty".into());
    }
    let mut aliases = HashSet::new();
    for m in members {
        if m.id == "main" || !identifier(&m.id) || !aliases.insert(&m.id) {
            return Err(format!("invalid or duplicate member alias: {}", m.id));
        }
        at.reference(&m.target, true)?;
    }
    Ok(())
}
