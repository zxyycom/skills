//! Name-only update, independent of display publication.
use super::*;

impl Eagle {
    pub(in crate::resource_records::eagle) fn rename_bound_card(
        &self,
        item_id: &str,
        title: &str,
    ) -> Result<(), String> {
        validate_title(self, item_id, title)?;
        self.check_path()?;
        self.check_web_library()?;
        self.transport
            .call(Tool::WebUpdate, json!({"id":item_id,"name":title}))?;
        Ok(())
    }
}

fn validate_title(eagle: &Eagle, item_id: &str, title: &str) -> Result<(), String> {
    if !valid_item_id(item_id)
        || eagle.fixed_index_id.as_deref() == Some(item_id)
        || title.trim().is_empty()
        || title.chars().any(char::is_control)
        || title.encode_utf16().count() > 255
    {
        return Err("Eagle INVALID_ARGUMENT: invalid item or title".into());
    }
    Ok(())
}
