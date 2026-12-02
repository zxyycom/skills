//! Publish only through the bound fixed index; never create a legacy pointer.

use super::*;

pub(super) const SLOT_PREFIX: &str = "rr-pending-";
pub(super) const LEGACY_WRITE_DISABLED: &str = "Eagle UNSUPPORTED: legacy pointer publication is disabled; fixed index writes require an explicit fixed item binding";

impl Eagle {
    pub(in crate::resource_records::eagle) fn preflight_publication(
        &self,
        revision: &str,
    ) -> Result<(), String> {
        if let Some(id) = &self.fixed_index_id {
            return self.fixed_preflight(id, revision);
        }
        Err(LEGACY_WRITE_DISABLED.into())
    }

    pub(in crate::resource_records::eagle) fn publish(
        &self,
        expected: &str,
        manifest: &Value,
        offered_revision: &mut Option<String>,
    ) -> Result<(), crate::resource_records::batch::CommitError> {
        if let Some(id) = &self.fixed_index_id {
            return self.publish_fixed(id, expected, manifest, offered_revision);
        }
        Err(LEGACY_WRITE_DISABLED.to_owned().into())
    }
}

pub(in crate::resource_records::eagle) fn reserved_slot_tag(tag: &str) -> bool {
    tag.to_ascii_lowercase().starts_with(SLOT_PREFIX)
}
