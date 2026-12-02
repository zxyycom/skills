//! Resolve only the card bound to the requested exact resource.
use super::*;
use crate::resource_records::projection::component;

pub(in crate::resource_records::eagle) fn name_target(
    m: &Value,
    reference: &str,
) -> Result<(String, String), String> {
    let parsed = ExactRef::parse(reference)?;
    let file = super::super::find_file(m, parsed)?
        .ok_or_else(|| format!("Eagle INVALID_REFERENCE: no direct file at {parsed}"))?;
    let id = required(file, "objectId")?;
    let versions = matching_versions(m, parsed, id)?;
    let title = current_title(&versions)?.to_owned();
    Ok((id.to_owned(), title))
}

fn matching_versions<'a, 'b>(
    m: &'a Value,
    parsed: ExactRef<'b>,
    id: &'b str,
) -> Result<Vec<BoundTitle<'a>>, String> {
    let mut selection = Selection {
        manifest: m,
        reference: parsed,
        id,
        versions: Vec::new(),
        heads: BTreeMap::new(),
        endpoints: 0,
        exact_versions: 0,
    };
    for r in resources(m)? {
        for v in super::super::array(r, "versions") {
            selection.visit(r, v)?;
        }
    }
    if selection.endpoints != 1 || selection.exact_versions != 1 {
        return Err("Eagle AMBIGUOUS_REFERENCE: not exactly one directly bound item".into());
    }
    Ok(selection.versions)
}

struct BoundTitle<'a> {
    title: &'a str,
    current: bool,
}

struct Selection<'a, 'b> {
    manifest: &'a Value,
    reference: ExactRef<'b>,
    id: &'b str,
    versions: Vec<BoundTitle<'a>>,
    heads: BTreeMap<&'a str, Option<ExactRef<'a>>>,
    endpoints: usize,
    exact_versions: usize,
}

impl<'a> Selection<'a, '_> {
    fn visit(&mut self, resource: &'a Value, version: &'a Value) -> Result<(), String> {
        let is_version =
            resource["id"] == self.reference.resource && version["id"] == self.reference.version;
        self.exact_versions += usize::from(is_version);
        let mut bound = false;
        for file in version
            .get("file")
            .into_iter()
            .chain(super::super::array(version, "members"))
        {
            if is_version {
                let endpoint = super::super::public_file_ref(version, file)?;
                if endpoint == self.reference.to_string()
                    || (self.reference.member == Some("main")
                        && endpoint == self.reference.version_ref())
                {
                    self.endpoints += 1;
                }
            }
            bound |= file["objectId"] == self.id;
        }
        if bound {
            self.add_matching(resource, version)?;
        }
        Ok(())
    }

    fn add_matching(&mut self, r: &'a Value, v: &'a Value) -> Result<(), String> {
        let lineage = if self.manifest["schemaVersion"] == 2 {
            required(r, "lineageId").and_then(|id| {
                if component(id) {
                    Ok(id)
                } else {
                    Err("Eagle INVALID_INDEX: invalid lineageId on name binding".into())
                }
            })?
        } else {
            r["lineageId"].as_str().unwrap_or_default()
        };
        let head = match self.heads.entry(lineage) {
            std::collections::btree_map::Entry::Occupied(entry) => *entry.get(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                *entry.insert(checked_head(self.manifest, lineage)?)
            }
        };
        let resource = required(r, "id")?;
        let version = required(v, "id")?;
        self.versions.push(BoundTitle {
            title: required(&v["snapshot"], "title")?,
            current: head.is_some_and(|head| head.resource == resource && head.version == version),
        });
        Ok(())
    }
}

// This is a check of the loaded binding, not a second read or a full
// projection. A real head may point to another card in this lineage.
fn checked_head<'a>(manifest: &'a Value, lineage: &str) -> Result<Option<ExactRef<'a>>, String> {
    let Some(raw) = manifest["currentByLineage"].get(lineage) else {
        return Ok(None);
    };
    let invalid = || {
        format!(
            "Eagle INVALID_INDEX: currentByLineage[{lineage}] is not a unique version in its lineage"
        )
    };
    let head = ExactRef::parse(raw.as_str().ok_or_else(invalid)?)
        .ok()
        .filter(|r| r.member.is_none())
        .ok_or_else(invalid)?;
    let mut candidates = resources(manifest)?
        .iter()
        .filter(|r| r["id"] == head.resource)
        .flat_map(|r| {
            super::super::array(r, "versions")
                .iter()
                .map(move |v| (r, v))
        })
        .filter(|(_, v)| v["id"] == head.version);
    match (candidates.next(), candidates.next()) {
        (Some((record, _)), None) if record["lineageId"] == lineage => Ok(Some(head)),
        _ => Err(invalid()),
    }
}

fn current_title<'a>(versions: &[BoundTitle<'a>]) -> Result<&'a str, String> {
    let mut current = versions.iter().filter(|v| v.current);
    match (current.next(), current.next()) {
        (Some(row), None) => Ok(row.title),
        (None, _) => {
            let first = versions
                .first()
                .ok_or("Eagle INVALID_INDEX: missing bound name")?;
            if versions.iter().any(|v| v.title != first.title) {
                return Err("Eagle AMBIGUOUS_REFERENCE: no current title for shared item".into());
            }
            Ok(first.title)
        }
        _ => Err("Eagle AMBIGUOUS_REFERENCE: multiple current titles".into()),
    }
}
