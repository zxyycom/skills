//! Supported original registration notes; display never rewrites their identity.
use super::*;
use crate::resource_records::eagle::projection::canonical_ref;
use serde::Serialize;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::resource_records::eagle) struct ObjectNote {
    pub format: String,
    pub library_id: String,
    pub key: String,
    #[serde(rename = "ref")]
    pub reference: String,
    pub sha256: String,
    pub filename: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versions: Option<Vec<Value>>,
}

impl ObjectNote {
    // Both import reconciliation and display readback use the same original.
    // The editable Eagle name is never a source of filename evidence.
    pub(in crate::resource_records::eagle) fn verify_original_name(
        &self,
        original: &Path,
        requested: &str,
    ) -> Result<(), String> {
        let observed = self
            .filename
            .as_deref()
            .or_else(|| original.file_name().and_then(|name| name.to_str()));
        if observed != Some(requested) {
            return Err(
                "Eagle ORIGINAL_NAME_MISMATCH: cannot verify the requested original filename"
                    .into(),
            );
        }
        Ok(())
    }

    pub(in crate::resource_records::eagle) fn decode(
        raw: &str,
        library: &str,
    ) -> Result<Self, String> {
        let mut n: Self = serde_json::from_str(raw)
            .map_err(|_| "Eagle INVALID_OBJECT: unsupported object annotation")?;
        if n.library_id != library {
            return Err("Eagle WRONG_LIBRARY: object annotation".into());
        }
        if n.format != OBJECT_TAG
            || n.key.trim().is_empty()
            || !valid_hash(&n.sha256)
            || n.request_hash.as_deref().is_some_and(|h| !valid_hash(h))
        {
            return Err("Eagle INVALID_OBJECT: object annotation identity".into());
        }
        n.reference = canonical_ref(&n.reference)?;
        Ok(n)
    }
}
