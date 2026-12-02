//! Explicit conversion of a bound fixed v1 index, guarded by its whole-file revision.
use super::*;

impl Eagle {
    pub(in crate::resource_records) fn migrate_fixed_index(
        &self,
        expected: &str,
        apply: bool,
    ) -> Result<Value, String> {
        let (id, loaded) = self.migration_source(expected)?;
        self.project(&loaded)?;
        let manifest = write::migration_baseline(&loaded.manifest)?;
        let snapshot = projection::project_manifest(&manifest, &self.library_id, expected)?;
        let unresolved = unresolved_parents(&snapshot);
        let next = fixed::encode_fixed(
            Some(id),
            Some(expected),
            loaded.seed_tag.as_deref(),
            &manifest,
        );
        if next.len() as u64 > MAX_INDEX {
            return Err("Eagle INVALID_INDEX: migrated fixed index exceeds size limit".into());
        }
        let revision = sha(&next);
        if apply {
            self.publish_migration(id, expected, &manifest, &revision)?;
        }
        Ok(json!({"status":if apply {"migrated"} else {"ready"},
            "libraryId":self.library_id,"itemId":id,"priorRevision":expected,"revision":revision,
            "unresolvedParents":unresolved}))
    }

    fn migration_source(&self, expected: &str) -> Result<(&str, Loaded), String> {
        if !valid_hash(expected) {
            return Err("Eagle INVALID_ARGUMENT: expected revision must be a SHA-256".into());
        }
        let id = self.fixed_index_id.as_deref().ok_or(INDEX_REQUIRED)?;
        let loaded = self.fixed_current(id)?;
        if loaded.revision != expected {
            return Err("Eagle STALE_INDEX: fixed index changed".into());
        }
        if loaded.manifest["schemaVersion"] != 1 {
            return Err("Eagle INVALID_INDEX: migration requires schema v1".into());
        }
        Ok((id, loaded))
    }

    fn publish_migration(
        &self,
        id: &str,
        expected: &str,
        manifest: &Value,
        revision: &str,
    ) -> Result<(), String> {
        let mut offered = None;
        self.publish_fixed(id, expected, manifest, &mut offered)
            .map_err(|e| e.to_string())?;
        if offered.as_deref() != Some(revision) {
            return Err("Eagle WRITE_OUTCOME_UNKNOWN: migration publication revision differs; reconcile before retry".into());
        }
        Ok(())
    }
}

fn unresolved_parents(snapshot: &crate::resource_records::projection::Snapshot) -> Vec<Value> {
    let versions = &snapshot.version_index.versions;
    snapshot
        .edges
        .iter()
        .filter(|edge| {
            edge.kind == "version-parent"
                && edge.terminal.is_none()
                && versions.get(&edge.from).is_some_and(|v| v.parent.is_none())
                && edge.to.as_ref().is_some_and(|to| versions.contains_key(to))
        })
        .map(|edge| {
            json!({
                "id": edge.id, "from": edge.from, "to": edge.to,
                "parent": null, "preservedIn": "relations"
            })
        })
        .collect()
}
