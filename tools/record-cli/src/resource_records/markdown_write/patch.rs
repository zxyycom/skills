use super::*;
use crate::resource_records::model::{Entry, Index};
use std::{fs, io::Write};

pub(super) struct Patch {
    pub(super) plan: Plan,
    card: Vec<u8>,
    index: Vec<u8>,
}

pub(super) struct Files {
    pub(super) card: PathBuf,
    pub(super) index: PathBuf,
}

impl Files {
    pub(super) fn fingerprints(&self) -> Result<Fingerprints, String> {
        let card = storage::read_file(&self.card)?;
        let index = storage::read_file(&self.index)?;
        Ok(Fingerprints::of(&card, &index))
    }
}

impl MarkdownWrite {
    pub(super) fn files(&self, source_path: &str) -> Result<Files, String> {
        Ok(Files {
            card: self.card_path(source_path)?,
            index: self.index_path()?,
        })
    }

    pub(super) fn patch(&self, edit: &Edit<'_>) -> Result<Patch, String> {
        let (mut catalog, index) = self.current_catalog()?;
        let entry = resource_entry(&mut catalog, edit.id)?;
        let card = storage::read_file(&self.card_path(&entry.source_path)?)?;
        let patched = rewrite_card(&card, entry, edit)?;
        let source_path = entry.source_path.clone();
        let new_index = if edit.expected == edit.set {
            index.clone()
        } else {
            storage::encode(&catalog)?
        };
        let plan = Plan {
            version: 1,
            id: edit.id.into(),
            source_path,
            before: Fingerprints::of(&card, &index),
            after: Fingerprints::of(&patched, &new_index),
        };
        Ok(Patch {
            plan,
            card: patched,
            index: new_index,
        })
    }

    fn current_catalog(&self) -> Result<(Index, Vec<u8>), String> {
        let (scanned, _) = storage::scan(&self.root, &self.resources_dir)?;
        let index_bytes = storage::read_file(&self.index_path()?).map_err(|e| {
            format!("existing Markdown index required; run explicit maintenance if authorized: {e}")
        })?;
        let index: Index = serde_json::from_slice(&index_bytes)
            .map_err(|e| format!("unreadable Markdown index: {e}"))?;
        if serde_json::to_value(&scanned).map_err(|e| e.to_string())?
            != serde_json::to_value(&index).map_err(|e| e.to_string())?
        {
            return Err(
                "Markdown index is stale; inspect and rebuild explicitly before writing".into(),
            );
        }
        Ok((scanned, index_bytes))
    }

    pub(super) fn commit_patch(&self, edit: &Edit<'_>, plan: &Plan) -> Result<(), String> {
        let patch = self.patch(edit)?;
        if patch.plan != *plan {
            return Err("Markdown card or index changed since planning".into());
        }
        if plan.before == plan.after {
            return Ok(());
        }
        let files = self.files(&plan.source_path)?;
        patch.publish(&files)
    }
}

impl Patch {
    fn publish(self, files: &Files) -> Result<(), String> {
        let card = stage(&files.card, &self.card)?;
        let index = stage(&files.index, &self.index)?;
        if files.fingerprints()? != self.plan.before {
            return Err("Markdown card or index changed before publication".into());
        }
        publish(card, &files.card)?;
        // The journal distinguishes an interrupted two-file publication; do not
        // silently overwrite an index that changed after card publication.
        let current = files.fingerprints()?;
        if current.card_sha256 != self.plan.after.card_sha256
            || current.index_sha256 != self.plan.before.index_sha256
        {
            return Err("after card publication, current card or index diverged".into());
        }
        publish(index, &files.index)
    }
}

fn resource_entry<'a>(catalog: &'a mut Index, id: &str) -> Result<&'a mut Entry, String> {
    let entry = catalog
        .records
        .iter_mut()
        .find(|e| e.record.id() == id)
        .ok_or_else(|| format!("Markdown record not found: {id}"))?;
    if !matches!(&entry.record, Record::Resource { .. }) {
        return Err(format!(
            "metadata-update requires a resource, not a collection: {id}"
        ));
    }
    Ok(entry)
}

fn rewrite_card(card: &[u8], entry: &mut Entry, edit: &Edit<'_>) -> Result<Vec<u8>, String> {
    let raw = std::str::from_utf8(card).map_err(|e| e.to_string())?;
    if model::fingerprint(raw) != entry.source_revision {
        return Err("source card changed while planning".into());
    }
    if entry.record.tags() != edit.expected {
        return Err(format!(
            "expected tags do not match current state for {}",
            edit.id
        ));
    }
    let patched = if edit.expected == edit.set {
        raw.to_owned()
    } else {
        tags::rewrite(raw, edit.set)?
    };
    let (after_record, _) = model::parse(&patched)?;
    verify_only_tags_changed(&entry.record, &after_record, edit.set)?;
    entry.source_revision = model::fingerprint(&patched);
    entry.record = after_record;
    Ok(patched.into_bytes())
}

fn stage(path: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile, String> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("no parent directory")?)
        .map_err(|e| e.to_string())?;
    tmp.write_all(bytes)
        .and_then(|()| {
            tmp.as_file()
                .set_permissions(fs::metadata(path)?.permissions())
        })
        .and_then(|()| tmp.as_file().sync_all())
        .map_err(|e| format!("stage {}: {e}", path.display()))?;
    Ok(tmp)
}

fn publish(file: tempfile::NamedTempFile, path: &Path) -> Result<(), String> {
    file.persist(path)
        .map_err(|e| format!("publish {}: {}", path.display(), e.error))?;
    #[cfg(unix)]
    fs::File::open(path.parent().ok_or("no parent directory")?)
        .and_then(|d| d.sync_all())
        .map_err(|e| format!("persist {} directory entry: {e}", path.display()))?;
    Ok(())
}
