//! Explicit V1 promotion or native empty-library bootstrap.

use super::{publication::SnapshotContent, *};
use std::{collections::HashMap, io::Write};

impl Eagle {
    pub(in crate::resource_records) fn initialize_current_index(
        &self,
        apply: bool,
    ) -> Result<Value, String> {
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

    fn existing_index(&self, anchor: &Anchor) -> Result<Value, String> {
        let loaded = self.load_from_anchor(anchor)?;
        self.project(&loaded)?;
        Ok(self.initialization_receipt("existing", &loaded.revision, Some(&loaded.item_id)))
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

    fn initialization_receipt(&self, status: &str, revision: &str, item_id: Option<&str>) -> Value {
        json!({"status":status,"libraryId":self.library_id,"revision":revision,"itemId":item_id})
    }

    fn assert_empty(&self) -> Result<(), String> {
        self.check_path()?;
        if !self
            .items(json!({"fullDetails":false,"limit":1,"offset":0}))?
            .is_empty()
        {
            return Err("Eagle INITIALIZATION_CONFLICT: no verified record identity and active library is not empty".into());
        }
        self.check_path()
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

    fn legacy(&self) -> Result<Option<Loaded>, String> {
        if !self.tagged_page(REVISION_TAG, 1, 0)?.is_empty() {
            return Err(
                "Eagle INDEX_CONFLICT: native revisions exist but the current pointer is missing"
                    .into(),
            );
        }
        let items = self.tagged(RECORD_TAG)?;
        if items.is_empty() {
            return Ok(None);
        }
        self.legacy_tip(items).map(Some)
    }

    fn legacy_tip(&self, items: Vec<Item>) -> Result<Loaded, String> {
        let mut chain = LegacyChain::default();
        for item in items {
            let note = self.record_note(&item, RECORD_FORMAT)?;
            let (doc, _) = self.document(&item, &note.sha256)?;
            chain.add(item, note.sha256, doc.parent.as_str())?;
        }
        let (revision, head) = chain.tip()?;
        let (doc, bytes) = self.document(head, revision)?;
        Ok(Loaded {
            manifest: doc.manifest,
            revision: revision.into(),
            item_id: head.id.clone(),
            bytes,
        })
    }
}

fn bootstrap_unknown(guard: &Path) -> String {
    format!(
        "Eagle INITIALIZATION_OUTCOME_UNKNOWN: inspect library and bootstrap guard before retry: {}",
        guard.display()
    )
}

#[derive(Default)]
struct LegacyChain {
    children: HashMap<Option<String>, String>,
    revisions: HashMap<String, Item>,
}

impl LegacyChain {
    fn add(&mut self, item: Item, revision: String, parent: Option<&str>) -> Result<(), String> {
        if self
            .children
            .insert(parent.map(str::to_owned), revision.clone())
            .is_some()
            || self.revisions.insert(revision, item).is_some()
        {
            return Err("Eagle SNAPSHOT_FORK: duplicate legacy revision or successor".into());
        }
        Ok(())
    }

    fn tip(&self) -> Result<(&str, &Item), String> {
        let mut current = self
            .children
            .get(&None)
            .ok_or("Eagle BROKEN_SNAPSHOT_CHAIN: no legacy root")?;
        let mut visited = 1;
        while let Some(next) = self.children.get(&Some(current.clone())) {
            visited += 1;
            if visited > self.revisions.len() {
                return Err("Eagle BROKEN_SNAPSHOT_CHAIN: legacy cycle".into());
            }
            current = next;
        }
        if visited != self.revisions.len() {
            return Err("Eagle BROKEN_SNAPSHOT_CHAIN: unreachable legacy revision".into());
        }
        Ok((current, &self.revisions[current]))
    }
}
