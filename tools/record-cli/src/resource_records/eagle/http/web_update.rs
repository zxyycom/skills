//! Eagle v2's native metadata patch and explicit write receipt.
use super::{CallError, ascii_json, card_id};
use serde_json::{Value, json};

pub(super) fn body(params: &Value) -> Result<String, String> {
    let id = card_id(params)?;
    let mut body = json!({"id":id});
    for field in ["name", "annotation"] {
        if let Some(value) = params.get(field) {
            let text = value
                .as_str()
                .ok_or_else(|| format!("invalid card {field}"))?;
            body[field] = json!(text);
        }
    }
    if let Some(tags) = params.get("tags") {
        let tags = tags
            .as_array()
            .filter(|tags| tags.iter().all(Value::is_string))
            .ok_or("invalid card tags")?;
        body["tags"] = json!(tags);
    }
    if body.as_object().is_some_and(|fields| fields.len() == 1) {
        return Err("missing card update fields".into());
    }
    Ok(ascii_json(&body.to_string()))
}

pub(super) fn response(status: u16, mut envelope: Value) -> Result<Value, CallError> {
    if envelope["status"] == "error"
        && let Some(message) = envelope["message"]
            .as_str()
            .filter(|m| !m.trim().is_empty())
    {
        return Err(CallError::Rejected(message.to_owned()));
    }
    if status == 200 && envelope["status"] == "success" {
        return Ok(envelope
            .get_mut("data")
            .map(Value::take)
            .unwrap_or(Value::Null));
    }
    Err(CallError::Unconfirmed(format!(
        "HTTP {status}: no valid Web API update receipt"
    )))
}
