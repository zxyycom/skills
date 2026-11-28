//! Stage a revision, verify Eagle saved it, then advance the current pointer.

use super::*;

const SLOT_PREFIX: &str = "rr-pending-";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::resource_records::eagle) struct PendingPublication {
    item_id: String,
    revision: String,
    parent: String,
}

pub(super) struct StagedSnapshot {
    _directory: tempfile::TempDir,
    pub(super) path: PathBuf,
}

pub(super) struct SnapshotContent {
    bytes: Vec<u8>,
    pub(super) revision: String,
}

impl Eagle {
    pub(in crate::resource_records::eagle) fn preflight_publication(
        &self,
        revision: &str,
    ) -> Result<(), String> {
        self.require_current(revision)?;
        if !self.tagged_page(&slot_tag(revision), 1, 0)?.is_empty() {
            return Err(
                "Eagle PENDING_PUBLICATION: reconcile unpublished index before another write"
                    .into(),
            );
        }
        Ok(())
    }

    pub(in crate::resource_records::eagle) fn pending_publication(
        &self,
        revision: &str,
    ) -> Result<Option<PendingPublication>, String> {
        self.check_path()?;
        let item = self.unique_tagged(
            &slot_tag(revision),
            "Eagle INDEX_CONFLICT: duplicate unpublished revisions",
        )?;
        let pending = item
            .map(|item| self.check_unpublished(item, revision))
            .transpose()?;
        self.check_path()?;
        Ok(pending)
    }

    fn check_unpublished(&self, item: Item, parent: &str) -> Result<PendingPublication, String> {
        let record = self.revision_note(&item)?;
        if record.parent.as_deref() != Some(parent) {
            return Err("Eagle INDEX_CONFLICT: invalid unpublished revision".into());
        }
        let (doc, _) = self.document(&item, &record.sha256)?;
        doc.require_parent(
            Some(parent),
            "Eagle INDEX_CONFLICT: unpublished revision parent",
        )?;
        Ok(PendingPublication {
            item_id: item.id,
            revision: record.sha256,
            parent: parent.into(),
        })
    }

    pub(in crate::resource_records::eagle) fn publish(
        &self,
        expected: &str,
        manifest: &Value,
    ) -> Result<(), String> {
        let content = SnapshotContent::encode(Some(expected), manifest)?;
        let stage = self.stage_snapshot(&content)?;
        let id = self.save_revision(expected, &stage.path, &content.revision)?;
        self.advance_pointer(expected, &self.pointer(&id, &content.revision))
    }

    fn save_revision(&self, parent: &str, path: &Path, revision: &str) -> Result<String, String> {
        let note = self.snapshot_note(REVISION_TAG, revision, "parent", json!(parent));
        self.preflight_publication(parent)?;
        let id = self.add_item(path, &[REVISION_TAG, &slot_tag(parent)], &note.to_string())?;
        poll(|| self.observe_saved_revision(parent, &id, revision))
            .map_err(|e| format!("Eagle WRITE_UNVERIFIED: staged revision {id}; {e}"))?;
        Ok(id)
    }

    fn observe_saved_revision(
        &self,
        parent: &str,
        id: &str,
        revision: &str,
    ) -> Result<Option<()>, String> {
        let Some(candidate) = self.pending_publication(parent)? else {
            return Ok(None);
        };
        if candidate.item_id != id || candidate.revision != revision {
            return Err("candidate differs from write receipt or fingerprint".into());
        }
        Ok(Some(()))
    }

    fn advance_pointer(&self, expected: &str, pointer: &Pointer) -> Result<(), String> {
        let anchor = self.checked_anchor(expected)?;
        // Preserve annotation extensions not owned by this client.
        let mut annotation = annotation(&anchor.item)?;
        annotation["currentIndex"] = json!(pointer);
        self.update_item(json!({"id":anchor.item.id,"annotation":annotation.to_string()}))?;
        self.confirm_pointer(pointer, Some(&anchor.pointer))
    }

    pub(super) fn stage_snapshot(
        &self,
        content: &SnapshotContent,
    ) -> Result<StagedSnapshot, String> {
        let stage = self.stage_dir()?;
        let path = stage
            .path()
            .join(format!("resource-records-{}.json", content.revision));
        fs::write(&path, &content.bytes).map_err(|e| format!("Eagle index stage: {e}"))?;
        Ok(StagedSnapshot {
            _directory: stage,
            path,
        })
    }

    pub(super) fn snapshot_note(
        &self,
        format: &str,
        revision: &str,
        field: &str,
        value: Value,
    ) -> Value {
        let mut note = json!({
            "format":format, "libraryId":self.library_id,
            "key":format!("snapshot:{revision}"), "sha256":revision
        });
        note[field] = value;
        note
    }
}

impl SnapshotContent {
    pub(super) fn encode(parent: Option<&str>, manifest: &Value) -> Result<Self, String> {
        let bytes = serde_json::to_vec(
            &json!({"format":SNAPSHOT_FORMAT,"parent":parent,"manifest":manifest}),
        )
        .map_err(|e| format!("Eagle index encoding: {e}"))?;
        if bytes.len() as u64 > MAX_INDEX {
            return Err("Eagle index exceeds size limit".into());
        }
        Ok(Self {
            revision: sha(&bytes),
            bytes,
        })
    }
}

pub(in crate::resource_records::eagle) fn reserved_slot_tag(tag: &str) -> bool {
    tag.to_ascii_lowercase().starts_with(SLOT_PREFIX)
}

fn slot_tag(parent: &str) -> String {
    // The caller has a verified SHA-256; the lookup key is shortened, not the evidence.
    format!("{SLOT_PREFIX}{}", &parent[..24])
}
