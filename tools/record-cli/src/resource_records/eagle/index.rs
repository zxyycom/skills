//! V1 manifest storage, current-index discovery, and guarded publication.

use super::*;
use serde::Serialize;
mod initialize;
mod local;
mod publication;
pub(super) use publication::reserved_slot_tag;

const MAX_INDEX: u64 = 128 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Pointer {
    format: String,
    library_id: String,
    pub(super) item_id: String,
    pub(super) revision: String,
}

#[derive(Debug)]
pub(super) struct Loaded {
    pub(super) manifest: Value,
    pub(super) revision: String,
    pub(super) item_id: String,
    bytes: Vec<u8>,
}

struct Anchor {
    item: Item,
    pointer: Pointer,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecordNote {
    format: String,
    library_id: String,
    key: String,
    sha256: String,
    parent: Option<String>,
    current_index: Option<Value>,
}

#[derive(Deserialize)]
struct Document {
    format: String,
    parent: Value,
    manifest: Value,
}

impl Eagle {
    fn record_note(&self, item: &Item, expected_format: &str) -> Result<RecordNote, String> {
        let note: RecordNote = serde_json::from_str(item.annotation.as_deref().unwrap_or(""))
            .map_err(|_| "Eagle INVALID_RECORD: invalid record annotation")?;
        if note.library_id != self.library_id {
            return Err("Eagle WRONG_LIBRARY: record library ID".into());
        }
        if note.format != expected_format
            || !valid_hash(&note.sha256)
            || note.key != format!("snapshot:{}", note.sha256)
        {
            return Err("Eagle INVALID_RECORD: format, key or fingerprint".into());
        }
        Ok(note)
    }

    fn anchor(&self) -> Result<Option<Anchor>, String> {
        self.unique_tagged(HEAD_TAG, "Eagle INDEX_CONFLICT: multiple current pointers")?
            .map(|item| self.parse_anchor(item))
            .transpose()
    }

    fn unique_tagged(&self, tag: &str, conflict: &str) -> Result<Option<Item>, String> {
        let mut items = self.tagged_page(tag, 2, 0)?;
        if items.len() > 1 {
            return Err(conflict.into());
        }
        Ok(items.pop())
    }

    fn parse_anchor(&self, item: Item) -> Result<Anchor, String> {
        require_tag(
            &item,
            RECORD_TAG,
            "Eagle INVALID_INDEX: pointer is not a legacy anchor",
        )?;
        let legacy = self.record_note(&item, RECORD_FORMAT)?;
        let pointer = self.resolve_pointer(&item.id, &legacy.sha256, legacy.current_index)?;
        Ok(Anchor { item, pointer })
    }

    fn resolve_pointer(
        &self,
        anchor: &str,
        legacy_revision: &str,
        current_index: Option<Value>,
    ) -> Result<Pointer, String> {
        let mut pointer: Pointer = serde_json::from_value(current_index.unwrap_or(Value::Null))
            .map_err(|_| "Eagle INVALID_INDEX: missing or malformed current pointer")?;
        if pointer.item_id == "$self" {
            pointer.item_id = anchor.into();
        }
        if pointer.library_id != self.library_id {
            return Err("Eagle WRONG_LIBRARY: current pointer library ID".into());
        }
        if pointer.format != HEAD_TAG
            || !valid_item_id(&pointer.item_id)
            || !valid_hash(&pointer.revision)
            || (pointer.item_id == anchor && pointer.revision != legacy_revision)
        {
            return Err("Eagle INVALID_INDEX: invalid current pointer".into());
        }
        Ok(pointer)
    }

    fn document(&self, item: &Item, expected: &str) -> Result<(Document, Vec<u8>), String> {
        let mut bytes = Vec::new();
        self.original(item, expected)?
            .take(MAX_INDEX + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Eagle INDEX_UNAVAILABLE: {e}"))?;
        if bytes.len() as u64 > MAX_INDEX || sha(&bytes) != expected {
            return Err("Eagle FINGERPRINT_MISMATCH: index bytes or size".into());
        }
        let doc: Document =
            serde_json::from_slice(&bytes).map_err(|_| "Eagle INVALID_INDEX: snapshot JSON")?;
        doc.validate(&self.library_id)?;
        Ok((doc, bytes))
    }

    fn current_document(&self, anchor: &Anchor) -> Result<Loaded, String> {
        let pointer = &anchor.pointer;
        let item = self
            .by_id(&pointer.item_id)?
            .ok_or("Eagle INDEX_UNAVAILABLE: pointed item missing")?;
        let native = item.id != anchor.item.id;
        let note = self.pointed_note(&item, native)?;
        if note.sha256 != pointer.revision {
            return Err("Eagle INDEX_CONFLICT: pointer does not match item annotation".into());
        }
        let (doc, bytes) = self.document(&item, &pointer.revision)?;
        if native {
            doc.require_parent(
                note.parent.as_deref(),
                "Eagle INVALID_INDEX: revision parent mismatch",
            )?;
        }
        Ok(Loaded {
            manifest: doc.manifest,
            revision: pointer.revision.clone(),
            item_id: item.id,
            bytes,
        })
    }

    fn pointed_note(&self, item: &Item, native: bool) -> Result<RecordNote, String> {
        if native {
            return self.revision_note(item);
        }
        require_tag(
            item,
            RECORD_TAG,
            "Eagle INDEX_CONFLICT: pointed anchor tag is missing",
        )?;
        self.record_note(item, RECORD_FORMAT)
    }

    fn revision_note(&self, item: &Item) -> Result<RecordNote, String> {
        require_tag(
            item,
            REVISION_TAG,
            "Eagle INDEX_CONFLICT: pointed revision tag is missing",
        )?;
        self.record_note(item, REVISION_TAG)
    }

    pub(super) fn load(&self) -> Result<Loaded, String> {
        self.check_path()?;
        let anchor = self.anchor()?.ok_or(INDEX_REQUIRED)?;
        self.load_from_anchor(&anchor)
    }

    fn load_from_anchor(&self, anchor: &Anchor) -> Result<Loaded, String> {
        let loaded = self.current_document(anchor)?;
        if self.anchor()?.as_ref().map(|a| &a.pointer) != Some(&anchor.pointer) {
            return Err("Eagle STALE_INDEX: current pointer changed during read".into());
        }
        self.check_path()?;
        Ok(loaded)
    }

    fn pointer(&self, item_id: &str, revision: &str) -> Pointer {
        Pointer {
            format: HEAD_TAG.into(),
            library_id: self.library_id.clone(),
            item_id: item_id.into(),
            revision: revision.into(),
        }
    }

    fn confirm_pointer(
        &self,
        expected: &Pointer,
        previous: Option<&Pointer>,
    ) -> Result<(), String> {
        poll(|| {
            self.check_path()?;
            let Some(anchor) = self.anchor()? else {
                return if previous.is_none() {
                    Ok(None)
                } else {
                    Err("current pointer disappeared".into())
                };
            };
            if previous == Some(&anchor.pointer) {
                return Ok(None);
            }
            if anchor.pointer != *expected {
                return Err("different current pointer".into());
            }
            self.current_document(&anchor)?;
            self.check_path()?;
            Ok(Some(()))
        })
        .map_err(|e| {
            format!("Eagle WRITE_UNVERIFIED: current pointer; reconcile before retry: {e}")
        })
    }

    pub(super) fn require_current(&self, revision: &str) -> Result<(), String> {
        self.checked_anchor(revision).map(|_| ())
    }

    fn checked_anchor(&self, revision: &str) -> Result<Anchor, String> {
        self.check_path()?;
        let anchor = self.anchor()?.ok_or(INDEX_REQUIRED)?;
        if anchor.pointer.revision != revision {
            return Err("Eagle STALE_INDEX: published revision changed".into());
        }
        self.check_path()?;
        Ok(anchor)
    }
}

impl Document {
    fn validate(&self, library_id: &str) -> Result<(), String> {
        if self.format != SNAPSHOT_FORMAT
            || !(self.parent.is_null() || self.parent.as_str().is_some_and(valid_hash))
            || self.manifest["schemaVersion"].as_u64() != Some(1)
            || !self.manifest["resources"].is_array()
            || !self.manifest["relations"].is_array()
        {
            return Err("Eagle INVALID_INDEX: snapshot schema".into());
        }
        if self.manifest["libraryId"] != library_id {
            return Err("Eagle WRONG_LIBRARY: manifest library ID".into());
        }
        Ok(())
    }

    fn require_parent(&self, expected: Option<&str>, message: &str) -> Result<(), String> {
        let found = self.parent.as_str();
        if found.is_none() || found != expected {
            return Err(message.into());
        }
        Ok(())
    }
}

fn annotation(item: &Item) -> Result<Value, String> {
    serde_json::from_str(item.annotation.as_deref().unwrap_or(""))
        .map_err(|_| "Eagle INVALID_RECORD: invalid record annotation".into())
}

fn require_tag(item: &Item, tag: &str, message: &str) -> Result<(), String> {
    if !item.tags.iter().any(|value| value == tag) {
        return Err(message.into());
    }
    Ok(())
}

const INDEX_REQUIRED: &str = "Eagle INDEX_REQUIRED: no current index; explicitly run maintenance initialize-index on the bound library";
