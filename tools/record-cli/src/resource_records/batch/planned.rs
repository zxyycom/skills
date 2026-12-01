use super::{Operation, Request, Target, WriteAdapter, check_identity};
use crate::resource_records::byte_copy::valid_sha256;
use serde_json::{Value, json};
use std::path::Path;

fn one(request: &Request) -> Result<&Operation, String> {
    match request.operations() {
        [op] => Ok(op),
        _ => Err("a bound plan covers exactly one operation".into()),
    }
}

impl Request {
    pub(in crate::resource_records) fn check_apply_mode(
        &self,
        expected: Option<&str>,
    ) -> Result<(), String> {
        if let Some(digest) = expected {
            one(self)?;
            if !valid_sha256(digest) {
                return Err("--expect-plan requires 64 lowercase hexadecimal characters".into());
            }
        }
        Ok(())
    }
}

// Only these public fields leave the process. A commit plan may contain
// adapter-private state including a staged source path.
fn public_fields(plan: &Value) -> Result<(&str, bool, &Value), String> {
    let digest = plan["planDigest"]
        .as_str()
        .filter(|v| valid_sha256(v))
        .ok_or("adapter returned no valid planDigest")?;
    let replayed = plan["replayed"]
        .as_bool()
        .ok_or("adapter returned no replay state")?;
    let summary = plan
        .get("summary")
        .filter(|v| v.is_object())
        .ok_or("adapter returned no plan summary")?;
    Ok((digest, replayed, summary))
}

pub(super) fn check_plan(plan: &Value, expected: &str) -> Result<(), String> {
    let (digest, _, _) = public_fields(plan)?;
    // For an authenticated replay the adapter returns the *original* receipt's
    // digest, not a new plan based on the current revision. An unrelated
    // digest must never authorize even display-only recovery.
    if digest == expected {
        Ok(())
    } else {
        Err("plan digest changed; run batch --preview again before applying".into())
    }
}

pub(in crate::resource_records) fn preview(
    request: &Request,
    file: &Path,
    target: &Target,
    adapter: &mut dyn WriteAdapter,
) -> Result<Value, String> {
    check_identity(request, target, adapter)?;
    one(request)?;
    let sources = request.sources(file, Some(&target.library_path))?;
    let source = sources[0].as_ref();
    let hashes: Vec<_> = sources
        .iter()
        .map(|s| s.as_ref().map(|s| s.description().sha256.as_str()))
        .collect();
    let operations = request.execution_operations(&hashes)?;
    let op = &operations[0];
    let plan = adapter.preview(op, source.map(|s| s.description()))?;
    if let Some(source) = source {
        source.recheck()?;
    }
    let (digest, replayed, summary) = public_fields(&plan)?;
    Ok(
        json!({"status":"previewed","libraryId":request.library_id(),
        "planDigest":digest,"replayed":replayed,"summary":summary}),
    )
}
