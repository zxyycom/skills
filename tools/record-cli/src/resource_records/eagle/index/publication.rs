//! Publish only through the bound fixed index; never create a legacy pointer.

use super::*;

pub(super) const SLOT_PREFIX: &str = "rr-pending-";
pub(super) const LEGACY_WRITE_DISABLED: &str = "Eagle UNSUPPORTED: legacy pointer publication is disabled; fixed index writes require an explicit fixed item binding";

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::resource_records::eagle) struct PendingPublication {
    pub(super) item_id: String,
    pub(super) revision: String,
    pub(super) parent: String,
}

impl Eagle {
    pub(in crate::resource_records::eagle) fn preflight_publication(
        &self,
        revision: &str,
    ) -> Result<(), String> {
        if let Some(id) = &self.fixed_index_id {
            return self.fixed_preflight(id, revision);
        }
        #[cfg(test)]
        if self.transport.can_publish_legacy_fixture() {
            return self.preflight_legacy_fixture(revision);
        }
        Err(LEGACY_WRITE_DISABLED.into())
    }

    pub(in crate::resource_records::eagle) fn pending_publication(
        &self,
        _revision: &str,
    ) -> Result<Option<PendingPublication>, String> {
        #[cfg(test)]
        if self.fixed_index_id.is_none() && self.transport.can_publish_legacy_fixture() {
            return self.pending_legacy_fixture(_revision);
        }
        Ok(None)
    }

    pub(in crate::resource_records::eagle) fn publish(
        &self,
        expected: &str,
        manifest: &Value,
        offered_revision: &mut Option<String>,
    ) -> Result<(), String> {
        if let Some(id) = &self.fixed_index_id {
            return self.publish_fixed(id, expected, manifest, offered_revision);
        }
        #[cfg(test)]
        if self.transport.can_publish_legacy_fixture() {
            return self.publish_legacy_fixture(expected, manifest);
        }
        Err(LEGACY_WRITE_DISABLED.into())
    }
}

pub(in crate::resource_records::eagle) fn reserved_slot_tag(tag: &str) -> bool {
    tag.to_ascii_lowercase().starts_with(SLOT_PREFIX)
}
