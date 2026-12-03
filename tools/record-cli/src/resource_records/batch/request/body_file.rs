//! Normalize the public file input to actual body text before typing or hashing.
use super::super::registration::SourceRoot;
use serde_json::{Map, Value};
use std::path::Path;

pub(super) fn resolve(
    document: &mut Value,
    file: &Path,
    library: Option<&Path>,
) -> Result<(), String> {
    let root = document.get("path_root").cloned();
    let Some(operations) = document.get_mut("operations").and_then(Value::as_array_mut) else {
        return Ok(());
    };
    let mut directory = None;
    for (i, operation) in operations.iter_mut().enumerate() {
        let Some(op) = operation.as_object_mut() else {
            continue;
        };
        if let Some(fields) = body_fields(op) {
            resolve_field(fields, &mut directory, root.as_ref(), file, library)
                .map_err(|e| format!("operation {}: {e}", i + 1))?;
        }
    }
    Ok(())
}

fn body_fields(op: &mut Map<String, Value>) -> Option<&mut Map<String, Value>> {
    match op.get("action").and_then(Value::as_str) {
        Some("register") if !op.contains_key("successor_of") => Some(op),
        Some("register" | "metadata-update") => op.get_mut("set").and_then(Value::as_object_mut),
        _ => None,
    }
}

fn resolve_field(
    fields: &mut Map<String, Value>,
    directory: &mut Option<SourceRoot>,
    root: Option<&Value>,
    file: &Path,
    library: Option<&Path>,
) -> Result<(), String> {
    let Some(body_file) = fields.shift_remove("body_file") else {
        return Ok(());
    };
    if fields.contains_key("body") {
        return Err("body and body_file are mutually exclusive".into());
    }
    let name = body_name(&body_file)?;
    if directory.is_none() {
        *directory = Some(open_root(root, file)?);
    }
    let body = directory
        .as_ref()
        .expect("opened")
        .read_body(name, library)?;
    fields.insert("body".into(), Value::String(body));
    Ok(())
}

fn body_name(body_file: &Value) -> Result<&Path, String> {
    let name = relative(Some(body_file), "body_file")?;
    if name
        .to_string_lossy()
        .split(['/', '\\'])
        .any(|part| part == "..")
        || !name
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md"))
    {
        return Err(
            "body_file must be a .md file beneath path_root without parent traversal".into(),
        );
    }
    Ok(name)
}

fn open_root(root: Option<&Value>, file: &Path) -> Result<SourceRoot, String> {
    let file = std::path::absolute(file).map_err(|e| e.to_string())?;
    let parent = file.parent().ok_or("request file has no parent")?;
    SourceRoot::open(&parent.join(relative(root, "path_root")?))
        .map_err(|e| format!("path_root: {e}"))
}

fn relative<'a>(value: Option<&'a Value>, field: &str) -> Result<&'a Path, String> {
    let text = match value {
        None => ".",
        Some(value) => value
            .as_str()
            .ok_or_else(|| format!("{field} must be a relative path"))?,
    };
    if text.trim().is_empty()
        || text.starts_with(['/', '\\'])
        || text.contains([':', '\0'])
        || Path::new(text).has_root()
    {
        return Err(format!("{field} must be a relative path"));
    }
    Ok(Path::new(text))
}
