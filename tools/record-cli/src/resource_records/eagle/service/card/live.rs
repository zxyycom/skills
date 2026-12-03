//! Verify the original bytes and read the display through the bound library's Web API.

use super::*;

impl Eagle {
    pub(super) fn check_web_library(&self) -> Result<(), String> {
        let info = self.transport.call(Tool::WebLibrary, json!({}))?;
        let path = info["path"]
            .as_str()
            .map(Path::new)
            .ok_or("Eagle PROTOCOL_ERROR: missing Web API library path")?;
        if library_identity(path)? != library_identity(&self.library)? {
            return Err("Eagle WRONG_LIBRARY: Web API active path differs from target".into());
        }
        Ok(())
    }

    fn verified_card_original_basename(&self, id: &CardIdentity) -> Result<String, String> {
        id.check()?;
        if self.fixed_index_id.as_deref() == Some(&id.item_id) {
            return Err("Eagle DISPLAY_CONFLICT: fixed index is not a media card".into());
        }
        // Legacy receipt readback verifies media. The published-display path
        // verifies only its directly bound metadata and does not use this method.
        // Web API v2 can omit deletion; retain the V4 metadata guard, without
        // trusting any original path in its result.
        self.check_path()?;
        if self
            .by_id(&id.item_id)?
            .is_none_or(|item| item.is_deleted == Some(true))
        {
            return Err(CONFLICT.into());
        }
        self.check_path()?;
        self.verified_object(&id.item_id, &id.sha256)
    }

    pub(super) fn read_card(
        &self,
        id: &CardIdentity,
        revision: Option<&str>,
    ) -> Result<LiveCard, String> {
        let basename = self.verified_card_original_basename(id)?;
        if let Some(revision) = revision {
            self.require_current(revision)?;
        }
        self.check_web_library()?;
        let data = self
            .transport
            .call(Tool::WebCard, json!({"id":id.item_id}))?;
        let item = web_item(data, &id.item_id, false)?;
        let live = LiveCard::from_item(item, id, &self.library_id, Path::new(&basename))?;
        self.check_web_library()?;
        Ok(live)
    }
}

impl LiveCard {
    fn from_item(
        item: Item,
        id: &CardIdentity,
        library: &str,
        path: &Path,
    ) -> Result<Self, String> {
        if item.is_deleted == Some(true) {
            return Err(CONFLICT.into());
        }
        let tagged = id.check_tags(&item.tags)?;
        let raw = item.annotation.ok_or(CONFLICT)?;
        let note = parse_note(&raw, library, id, Some(path))?;
        Ok(Self {
            display: Display {
                title: item.name.ok_or(CONFLICT)?,
                annotation: raw,
            },
            note,
            tagged,
        })
    }
}

// The id filter returns a single item; list responses use data.data + pagination.
// Do not pick the first candidate if the server ignored or widened the filter.
pub(super) fn web_item(mut data: Value, id: &str, require_tags: bool) -> Result<Item, String> {
    if data.get("id").is_none()
        && data["total"] == 1
        && data["offset"] == 0
        && let Some(rows) = data["data"].as_array_mut()
        && rows.len() == 1
    {
        data = rows[0].take();
    }
    if require_tags && !data["tags"].is_array() {
        return Err("Eagle PROTOCOL_ERROR: missing Web API card tags".into());
    }
    let item: Item = serde_json::from_value(data)
        .map_err(|_| "Eagle PROTOCOL_ERROR: expected one Web API card")?;
    if item.id != id {
        return Err(CONFLICT.into());
    }
    Ok(item)
}
