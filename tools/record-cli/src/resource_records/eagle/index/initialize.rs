//! Inspect historical indexes or create one synthetic seed in the explicit trial.

use super::{super::projection::inspect_untitled_ids, publication::LEGACY_WRITE_DISABLED, *};
use std::collections::HashMap;

impl Eagle {
    pub(in crate::resource_records) fn initialize_current_index(
        &self,
        apply: bool,
    ) -> Result<Value, String> {
        if let Some(id) = &self.fixed_index_id {
            return self.inspect_fixed(id);
        }
        if self.fixed_trial {
            return self.initialize_fixed_trial(apply);
        }
        #[cfg(test)]
        if self.transport.can_publish_legacy_fixture() {
            return self.initialize_legacy_fixture(apply);
        }
        if apply {
            return Err(LEGACY_WRITE_DISABLED.into());
        }
        self.inspect_historical()
    }

    fn inspect_fixed(&self, id: &str) -> Result<Value, String> {
        let loaded = self.fixed_current(id)?;
        self.inspection_receipt("existing", &loaded)
    }

    fn inspect_historical(&self) -> Result<Value, String> {
        self.check_path()?;
        if let Some(anchor) = self.anchor()? {
            return self.existing_index(&anchor);
        }
        if let Some(legacy) = self.legacy()? {
            self.check_path()?;
            return self.inspection_receipt("read-only", &legacy);
        }
        self.assert_empty()?;
        Ok(json!({"status":"read-only","libraryId":self.library_id}))
    }

    pub(super) fn existing_index(&self, anchor: &Anchor) -> Result<Value, String> {
        let loaded = self.load_from_anchor(anchor)?;
        self.inspection_receipt("existing", &loaded)
    }

    fn inspection_receipt(&self, status: &str, loaded: &Loaded) -> Result<Value, String> {
        let untitled = inspect_untitled_ids(loaded, &self.library_id)?;
        let mut receipt =
            self.initialization_receipt(status, &loaded.revision, Some(&loaded.item_id));
        if !untitled.is_empty() {
            receipt["untitledRecordIds"] = json!(untitled);
        }
        Ok(receipt)
    }

    pub(super) fn initialization_receipt(
        &self,
        status: &str,
        revision: &str,
        item_id: Option<&str>,
    ) -> Value {
        json!({"status":status,"libraryId":self.library_id,"revision":revision,"itemId":item_id})
    }

    pub(super) fn assert_empty(&self) -> Result<(), String> {
        self.check_path()?;
        if !self
            .items(json!({"fullDetails":false,"limit":1,"offset":0}))?
            .is_empty()
        {
            return Err("Eagle INITIALIZATION_CONFLICT: no verified record identity and active library is not empty".into());
        }
        self.check_path()
    }

    fn initialize_fixed_trial(&self, apply: bool) -> Result<Value, String> {
        self.check_path()?;
        let manifest = json!({"schemaVersion":2,"libraryId":self.library_id,"resources":[],"relations":[],
                "currentByLineage":{},"idHighWater":0,"receipts":{},"cardPlans":{}});
        if !apply {
            return Ok(json!({"status":"ready","libraryId":self.library_id}));
        }
        self.hold_fixed_writer()?;
        let stage = self.stage_dir()?;
        let token = stage
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("Eagle fixed trial: missing stage identity")?;
        let tag = format!("rr-fixed-trial-seed-{token}");
        let bytes = super::fixed::encode_fixed(None, None, Some(&tag), &manifest);
        let revision = sha(&bytes);
        let source = stage.path().join(format!("{tag}.json"));
        fs::write(&source, bytes).map_err(|e| format!("Eagle index stage: {e}"))?;
        eprintln!(
            "Eagle fixed trial seed tag: {tag}; if the add receipt is lost, inspect this tag before starting another trial"
        );
        let id = self.add_item(&source, &[&tag], "")?;
        self.confirm_trial_seed(&id, &revision, &tag)
    }

    fn confirm_trial_seed(&self, id: &str, revision: &str, tag: &str) -> Result<Value, String> {
        let loaded = self
            .fixed_current(id)
            .map_err(|e| format!("Eagle WRITE_OUTCOME_UNKNOWN: bootstrap item {id}: {e}"))?;
        if loaded.revision != revision {
            return Err(format!(
                "Eagle WRITE_OUTCOME_UNKNOWN: bootstrap bytes differ for {id}"
            ));
        }
        self.project(&loaded)?;
        let mut receipt = self.initialization_receipt("initialized", revision, Some(id));
        receipt["trialSeedTag"] = json!(tag);
        Ok(receipt)
    }

    pub(super) fn legacy(&self) -> Result<Option<Loaded>, String> {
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
            seed_tag: None,
        })
    }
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
