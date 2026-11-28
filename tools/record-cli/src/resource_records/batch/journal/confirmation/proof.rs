use super::Scope;
use crate::resource_records::batch::{Operation, journal::replay::Pending};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CurrentEvidence {
    library_id: String,
    revision: String,
    item_id: String,
    object: ObjectEvidence,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ObjectEvidence {
    item_id: String,
    #[serde(rename = "ref")]
    reference: String,
    sha256: String,
}

#[derive(Deserialize)]
struct Registration<'a> {
    reference: &'a str,
    sha256: &'a str,
    source: &'a Path,
}

pub(super) fn check_pending_binding(
    scope: &Scope<'_>,
    pending: &Pending<'_>,
) -> Result<bool, String> {
    if scope.recovery.library.adapter != "eagle" {
        return Err("only Eagle registration confirmation is supported".into());
    }
    let registration = registration(pending)?;
    if pending.origin.is_none() {
        return Ok(pending.has_recovery_binding);
    }
    let stage = registration
        .source
        .parent()
        .ok_or("journal has no source stage")?;
    check_stage_binding(stage, &scope.recovery.dir)?;
    Ok(true)
}

fn check_stage_binding(stage: &Path, recovery: &Path) -> Result<(), String> {
    // This batch build passes a disposable recovery-local copy to the adapter.
    // V1 journals written before staging had no origin and may point to an
    // earlier original location; it is never opened during confirmation.
    let has_stage_name = stage
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("batch-source-"));
    if !has_stage_name || stage.parent() != Some(recovery) {
        return Err("journal's recorded source stage does not match the recovery directory".into());
    }
    Ok(())
}

fn registration<'a>(pending: &Pending<'a>) -> Result<Registration<'a>, String> {
    let Operation::Register {
        reference,
        expected_sha256,
        ..
    } = pending.operation
    else {
        return Err("only Eagle registration confirmation is supported".into());
    };
    let reg = pending
        .plan
        .get("registration")
        .ok_or("missing registration plan")?;
    let reg = Registration::deserialize(reg).map_err(|_| "malformed registration plan")?;
    if reg.reference != reference.replace('#', "/") || !sha256(reg.sha256) {
        return Err("registration plan does not match the original reference and digest".into());
    }
    check_input_digest(pending, expected_sha256.as_deref(), reg.sha256)?;
    Ok(reg)
}

fn check_input_digest(
    pending: &Pending<'_>,
    expected: Option<&str>,
    digest: &str,
) -> Result<(), String> {
    if expected.is_some_and(|expected| expected != digest)
        || pending
            .origin
            .is_some_and(|origin| origin.sha256() != digest)
    {
        return Err("registration plan digest conflicts with journaled source evidence".into());
    }
    Ok(())
}

pub(super) fn checked_evidence(
    library: &str,
    pending: &Pending<'_>,
    evidence: &CurrentEvidence,
) -> Result<(), String> {
    let plan = registration(pending)?;
    if evidence.library_id != library || !sha256(&evidence.revision) || blank(&evidence.item_id) {
        return Err(
            "current index evidence does not identify the bound library and revision".into(),
        );
    }
    if blank(&evidence.object.item_id)
        || evidence.object.reference != plan.reference
        || evidence.object.sha256 != plan.sha256
    {
        return Err("current object evidence does not match the original registration plan".into());
    }
    Ok(())
}

fn sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn blank(value: &str) -> bool {
    value.trim().is_empty() || value.contains('\0')
}
