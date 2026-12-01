//! Resolve only the card bound to the requested exact resource.
use super::*;

pub(in crate::resource_records::eagle) fn name_target(
    m: &Value,
    reference: &str,
) -> Result<(String, String), String> {
    let parsed = ExactRef::parse(reference)?;
    let id = required(super::super::exact_file(m, reference)?, "objectId")?;
    let versions = matching_versions(m, &parsed, id)?;
    let title = current_title(&versions)?;
    Ok((id.to_owned(), title))
}

fn matching_versions(m: &Value, parsed: &ExactRef<'_>, id: &str) -> Result<Vec<Value>, String> {
    let mut selection = Selection {
        manifest: m,
        reference: parsed,
        id,
        versions: Vec::new(),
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

struct Selection<'a, 'b> {
    manifest: &'a Value,
    reference: &'a ExactRef<'b>,
    id: &'a str,
    versions: Vec<Value>,
    endpoints: usize,
    exact_versions: usize,
}

impl Selection<'_, '_> {
    fn visit(&mut self, resource: &Value, version: &Value) -> Result<(), String> {
        let is_version =
            resource["id"] == self.reference.resource && version["id"] == self.reference.version;
        self.exact_versions += usize::from(is_version);
        for file in version
            .get("file")
            .into_iter()
            .chain(super::super::array(version, "members"))
        {
            if is_version
                && super::super::public_file_ref(version, file)? == self.reference.to_string()
            {
                self.endpoints += 1;
            }
            if file["objectId"] == self.id {
                add_matching(&mut self.versions, self.manifest, resource, version)?;
            }
        }
        Ok(())
    }
}

fn add_matching(result: &mut Vec<Value>, m: &Value, r: &Value, v: &Value) -> Result<(), String> {
    let lineage = r["lineageId"].as_str().unwrap_or_default();
    let reference = format!("{}@{}", required(r, "id")?, required(v, "id")?);
    let active = index::version_current(m["currentByLineage"].get(lineage), v, &reference);
    result.push(json!({"title":required(&v["snapshot"], "title")?,"current":active}));
    Ok(())
}

fn current_title(versions: &[Value]) -> Result<String, String> {
    let current: Vec<_> = versions.iter().filter(|v| v["current"] == true).collect();
    match current.as_slice() {
        [row] => Ok(required(row, "title")?.to_owned()),
        [] => shared_title(versions),
        _ => Err("Eagle AMBIGUOUS_REFERENCE: multiple current titles".into()),
    }
}

fn shared_title(versions: &[Value]) -> Result<String, String> {
    let first = required(&versions[0], "title")?;
    if versions.iter().any(|v| v["title"] != first) {
        return Err("Eagle AMBIGUOUS_REFERENCE: no current title for shared item".into());
    }
    Ok(first.to_owned())
}
