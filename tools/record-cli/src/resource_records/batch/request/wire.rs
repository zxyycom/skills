//! Select the internal variant from the public operation shape. Private tags
//! are never accepted as wire actions; typed decoding rejects surplus fields.
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

pub(super) fn normalize(document: &mut Value) -> Result<(), String> {
    let fields = document
        .as_object_mut()
        .ok_or("request must be a YAML mapping")?;
    let batch_id = fields.get("request_id").cloned();
    if let Some(ops) = fields.get_mut("operations").and_then(Value::as_array_mut) {
        for (i, op) in ops.iter_mut().enumerate() {
            let op = op
                .as_object_mut()
                .ok_or_else(|| format!("operation {}: expected a YAML mapping", i + 1))?;
            bind_identity(op, batch_id.as_ref(), i)
                .map_err(|e| format!("operation {}: {e}", i + 1))?;
            normalize_op(op).map_err(|e| format!("operation {}: {e}", i + 1))?;
        }
    }
    Ok(())
}

fn bind_identity(
    op: &mut Map<String, Value>,
    batch_id: Option<&Value>,
    index: usize,
) -> Result<(), String> {
    if op.contains_key("batch_context") {
        return Err("batch_context is internal".into());
    }
    if let Some(id) = batch_id {
        let id = id
            .as_str()
            .filter(|s| !s.trim().is_empty() && !s.contains('\0'))
            .ok_or("request_id must be nonempty text")?;
        if op.get("action").and_then(Value::as_str) != Some("register")
            || !(op.contains_key("target_id") || op.contains_key("successor_of"))
            || op.contains_key("request_id")
        {
            return Err(
                "batch request_id supports keyed register operations without per-item request_id"
                    .into(),
            );
        }
        let key = format!("batch:{:x}:{}", Sha256::digest(id.as_bytes()), index + 1);
        op.insert("request_id".into(), Value::String(key));
    } else if op
        .get("request_id")
        .and_then(Value::as_str)
        .is_some_and(reserved_batch_key)
    {
        return Err("request_id prefix batch: is reserved".into());
    }
    Ok(())
}

fn reserved_batch_key(value: &str) -> bool {
    let Some((hash, index)) = value.strip_prefix("batch:").and_then(|s| s.split_once(':')) else {
        return false;
    };
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        && index
            .parse::<usize>()
            .is_ok_and(|n| n > 0 && n.to_string() == index)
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
