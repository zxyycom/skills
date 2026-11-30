//! Test-only compatibility harness for old pointer fixtures.
//! Production inspects historical pointers only through explicit maintenance.

use super::{
    publication::{PendingPublication, SLOT_PREFIX},
    *,
};
use std::io::Write;

pub(super) struct StagedSnapshot {
    _directory: tempfile::TempDir,
    pub(super) path: PathBuf,
}

pub(super) struct SnapshotContent {
    bytes: Vec<u8>,
    pub(super) revision: String,
}

impl Eagle {
    pub(super) fn preflight_legacy_fixture(&self, revision: &str) -> Result<(), String> {
        self.require_current(revision)?;
        if !self.tagged_page(&slot_tag(revision), 1, 0)?.is_empty() {
            return Err(
                "Eagle PENDING_PUBLICATION: reconcile unpublished index before another write"
                    .into(),
            );
        }
        Ok(())
    }

    pub(super) fn pending_legacy_fixture(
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

    pub(super) fn publish_legacy_fixture(
        &self,
        expected: &str,
        manifest: &Value,
    ) -> Result<(), String> {
        let content = SnapshotContent::encode(Some(expected), manifest)?;
        let stage = self.stage_snapshot(&content)?;
        let id = self.save_revision(expected, &stage.path, &content.revision)?;
        self.advance_pointer(expected, &self.pointer(&id, &content.revision))
    }

    pub(super) fn initialize_legacy_fixture(&self, apply: bool) -> Result<Value, String> {
        self.check_path()?;
        if let Some(anchor) = self.anchor()? {
            return self.existing_index(&anchor);
        }
        let Some(legacy) = self.legacy()? else {
            return self.initialize_empty(apply);
        };
        self.project(&legacy)?;
        self.check_path()?;
        let status = if apply {
            self.promote_legacy(&legacy)?;
            "initialized"
        } else {
            "ready"
        };
        Ok(self.initialization_receipt(status, &legacy.revision, Some(&legacy.item_id)))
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
    fn initialize_empty(&self, apply: bool) -> Result<Value, String> {
        self.assert_empty()?;
        let manifest =
            json!({"schemaVersion":1,"libraryId":self.library_id,"resources":[],"relations":[]});
        let content = SnapshotContent::encode(None, &manifest)?;
        let guard = self.bootstrap_guard()?;
        if !apply {
            return Ok(self.initialization_receipt("ready", &content.revision, None));
        }
        let id = self.bootstrap(&content, &guard)?;
        Ok(self.initialization_receipt("initialized", &content.revision, Some(&id)))
    }

    fn bootstrap_guard(&self) -> Result<PathBuf, String> {
        let cache = self.default_cache()?;
        self.check_local_path(&cache)?;
        // Key the guard by physical library, independent of user ID or mirror override.
        let key = sha(self.library.to_string_lossy().as_bytes());
        let guard = cache.join(format!("bootstrap-{key}.json"));
        match fs::symlink_metadata(&guard) {
            Ok(_) => Err(bootstrap_unknown(&guard)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(guard),
            Err(e) => Err(format!("Eagle bootstrap guard: {e}")),
        }
    }

    fn bootstrap(&self, content: &SnapshotContent, guard: &Path) -> Result<String, String> {
        let staged = self.stage_snapshot(content)?;
        let cache = guard
            .parent()
            .ok_or("Eagle bootstrap guard: missing directory")?;
        self.prepare_local_dir(cache)?;
        self.assert_empty()?;
        self.record_attempt(guard, &content.revision)?;
        let pointer = self.pointer("$self", &content.revision);
        let note = self.snapshot_note(
            RECORD_FORMAT,
            &content.revision,
            "currentIndex",
            json!(pointer),
        );
        let id = self.add_item(&staged.path, &[RECORD_TAG, HEAD_TAG], &note.to_string())?;
        self.confirm_pointer(&self.pointer(&id, &content.revision), None)?;
        Ok(id)
    }

    fn record_attempt(&self, guard: &Path, revision: &str) -> Result<(), String> {
        let mut pending = File::options()
            .write(true)
            .create_new(true)
            .open(guard)
            .map_err(|e| {
                if e.kind() == io::ErrorKind::AlreadyExists {
                    bootstrap_unknown(guard)
                } else {
                    format!("Eagle bootstrap guard: {e}")
                }
            })?;
        let evidence =
            json!({"libraryId":self.library_id,"revision":revision,"status":"attempted"});
        pending
            .write_all(evidence.to_string().as_bytes())
            .and_then(|()| pending.sync_all())
            .map_err(|e| format!("Eagle bootstrap guard: {e}"))
    }

    fn promote_legacy(&self, loaded: &Loaded) -> Result<(), String> {
        let mut item = self
            .by_id(&loaded.item_id)?
            .ok_or("Eagle STALE_INDEX: missing legacy head")?;
        let mut annotation = self.check_legacy_anchor(&item, loaded)?;
        self.require_legacy_head(loaded)?;
        let pointer = self.pointer(&loaded.item_id, &loaded.revision);
        annotation["currentIndex"] = json!(pointer);
        item.tags.push(HEAD_TAG.into());
        self.update_item(
            json!({"id":item.id,"tags":item.tags,"annotation":annotation.to_string()}),
        )?;
        self.confirm_pointer(&pointer, None)
    }

    fn check_legacy_anchor(&self, item: &Item, loaded: &Loaded) -> Result<Value, String> {
        let note = self.record_note(item, RECORD_FORMAT)?;
        if note.sha256 != loaded.revision || !item.tags.iter().any(|tag| tag == RECORD_TAG) {
            return Err("Eagle STALE_INDEX: legacy head annotation changed".into());
        }
        annotation(item)
    }

    fn require_legacy_head(&self, loaded: &Loaded) -> Result<(), String> {
        let again = self
            .legacy()?
            .ok_or("Eagle STALE_INDEX: legacy library disappeared")?;
        if self.anchor()?.is_some()
            || again.revision != loaded.revision
            || again.item_id != loaded.item_id
        {
            return Err("Eagle STALE_INDEX: library changed before initialization".into());
        }
        Ok(())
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
}

fn bootstrap_unknown(guard: &Path) -> String {
    format!(
        "Eagle INITIALIZATION_OUTCOME_UNKNOWN: inspect library and bootstrap guard before retry: {}",
        guard.display()
    )
}

fn annotation(item: &Item) -> Result<Value, String> {
    serde_json::from_str(item.annotation.as_deref().unwrap_or(""))
        .map_err(|_| "Eagle INVALID_RECORD: invalid record annotation".into())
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

fn slot_tag(parent: &str) -> String {
    // The caller has a verified SHA-256; the lookup key is shortened, not the evidence.
    format!("{SLOT_PREFIX}{}", &parent[..24])
}
