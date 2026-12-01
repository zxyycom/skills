//! Validate owned originals and frozen aliases from the Eagle manifest.

use super::{optional, required};
use crate::resource_records::{
    eagle::{valid_hash, valid_item_id},
    projection::{ExactRef, MemberTarget, Object},
};
use serde_json::Value;
use std::collections::HashMap;

/// A locator can be reused across records, but binds one digest in the index.
#[derive(Default)]
pub(super) struct Originals {
    fingerprints: HashMap<String, String>,
}

impl Originals {
    pub(super) fn project(&mut self, value: &Value, expected: &str) -> Result<Object, String> {
        let OriginalIdentity { locator, sha256 } = original_identity(value, expected)?;
        if let Some(prior) = self.fingerprints.insert(locator.into(), sha256.into())
            && prior != sha256
        {
            return Err(format!(
                "Eagle INVALID_OBJECT: conflicting fingerprints for {locator}"
            ));
        }
        Ok(Object {
            locator: locator.into(),
            sha256: sha256.into(),
            filename: optional(value, "filename")?,
        })
    }
}

struct OriginalIdentity<'a> {
    locator: &'a str,
    sha256: &'a str,
}

fn original_identity<'a>(value: &'a Value, expected: &str) -> Result<OriginalIdentity<'a>, String> {
    if value.get("target").is_some() {
        return Err(format!(
            "Eagle INVALID_INDEX: owned original {expected} cannot also be an alias"
        ));
    }
    let locator = required(value, "objectId")?;
    let sha256 = required(value, "sha256")?;
    required(value, "registrationKey")?;
    if !valid_item_id(locator) || !valid_hash(sha256) {
        return Err(invalid_identity(expected));
    }
    verify_original_binding(value, expected, locator)?;
    Ok(OriginalIdentity { locator, sha256 })
}

fn verify_original_binding(value: &Value, expected: &str, locator: &str) -> Result<(), String> {
    if canonical_ref(required(value, "ref")?)? != expected
        || value.get("itemId").is_some_and(|item| item != locator)
    {
        return Err(invalid_identity(expected));
    }
    Ok(())
}

fn invalid_identity(expected: &str) -> String {
    format!("Eagle INVALID_OBJECT: invalid object identity for {expected}")
}

// Normalize an original locator's ref; relation endpoints retain explicit /main.
pub(in crate::resource_records::eagle) fn canonical_ref(text: &str) -> Result<String, String> {
    let mut reference = ExactRef::parse(text)?;
    if reference.member == Some("main") {
        reference.member = None;
    }
    Ok(reference.to_string())
}

pub(super) fn frozen_alias(member: &Value) -> Result<MemberTarget, String> {
    if ["file", "ref", "objectId", "itemId", "registrationKey"]
        .iter()
        .any(|field| member.get(field).is_some())
    {
        return Err("Eagle INVALID_INDEX: frozen alias cannot also own an original".into());
    }
    let hash = required(member, "sha256")?;
    if !valid_hash(hash) {
        return Err("Eagle INVALID_INDEX: invalid pack fingerprint".into());
    }
    Ok(MemberTarget::Alias {
        reference: ExactRef::parse(required(member, "target")?)?.to_string(),
        sha256: Some(hash.into()),
        role: optional(member, "role")?,
    })
}
