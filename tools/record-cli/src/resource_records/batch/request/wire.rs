//! Select the internal variant from the public operation shape. Private tags
//! are never accepted as wire actions; typed decoding rejects surplus fields.
use serde_json::{Map, Value};

pub(super) fn normalize(document: &mut Value) -> Result<(), String> {
    let fields = document
        .as_object_mut()
        .ok_or("request must be a YAML mapping")?;
    if let Some(ops) = fields.get_mut("operations").and_then(Value::as_array_mut) {
        for (i, op) in ops.iter_mut().enumerate() {
            let op = op
                .as_object_mut()
                .ok_or_else(|| format!("operation {}: expected a YAML mapping", i + 1))?;
            normalize_op(op).map_err(|e| format!("operation {}: {e}", i + 1))?;
        }
    }
    Ok(())
}

fn normalize_op(op: &mut Map<String, Value>) -> Result<(), String> {
    if op.contains_key("path_root") {
        return Err("path_root belongs at request level, not inside an operation".into());
    }
    // Serde's derived struct decoder also accepts positional sequences.
    // Wire metadata is always keyed, including an explicitly empty map.
    for key in ["expected", "set"] {
        if op.get(key).is_some_and(|v| !v.is_object()) {
            return Err(format!("{key} must be a YAML mapping of metadata fields"));
        }
    }
    match op.get("action").and_then(Value::as_str) {
        Some("metadata-update") if op.contains_key("ref") => {
            op.insert("action".into(), "metadata-update-ref".into());
        }
        Some("register") if op.contains_key("successor_of") => {
            op.insert("action".into(), "successor".into());
        }
        Some("register") => return first_registration(op),
        Some("successor" | "register-auto" | "metadata-update-ref") => {
            return Err("unknown public action; use register or metadata-update".into());
        }
        _ => {}
    }
    Ok(())
}

fn first_registration(op: &mut Map<String, Value>) -> Result<(), String> {
    if op.contains_key("metadata") {
        return Err("unknown field `metadata`; register metadata is top-level".into());
    }
    let auto = op.contains_key("target_id");
    if auto {
        if op.remove("target_id") != Some(Value::from("auto")) {
            return Err("first registration requires target_id: auto or an explicit ref".into());
        }
        op.insert("action".into(), "register-auto".into());
    }
    let mut metadata = std::mem::take(op);
    let selector = if auto { "request_id" } else { "ref" };
    for field in ["action", selector, "source", "expected_sha256"] {
        if let Some(v) = metadata.remove(field) {
            op.insert(field.into(), v);
        }
    }
    op.insert("metadata".into(), Value::Object(metadata));
    Ok(())
}
