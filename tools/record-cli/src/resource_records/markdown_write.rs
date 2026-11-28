//! Write adapter for existing Markdown cards and their derived index.
mod patch;
mod readback;
mod tags;
#[cfg(test)]
mod tests;

use super::{
    batch::{Metadata, Observation, Operation, Source, WriteAdapter},
    cli::storage,
    model::{self, Record},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub(super) struct MarkdownWrite {
    root: PathBuf,
    resources_dir: String,
    library_id: String,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Plan {
    version: u32,
    id: String,
    source_path: String,
    before: Fingerprints,
    after: Fingerprints,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Fingerprints {
    card_sha256: String,
    index_sha256: String,
}

impl Fingerprints {
    fn of(card: &[u8], index: &[u8]) -> Self {
        Self {
            card_sha256: digest(card),
            index_sha256: digest(index),
        }
    }
}

struct Edit<'a> {
    id: &'a str,
    expected: &'a [String],
    set: &'a [String],
}

impl<'a> Edit<'a> {
    fn from_op(operation: &'a Operation) -> Result<Self, String> {
        if let Operation::MetadataUpdate { id, expected, set } = operation
            && let (Some(expected), Some(set)) = (only_tags(expected), only_tags(set))
        {
            return Ok(Self { id, expected, set });
        }
        Err(format!(
            "Markdown cannot represent {} losslessly; only metadata-update tags is supported",
            operation.action()
        ))
    }
}

fn only_tags(metadata: &Metadata) -> Option<&[String]> {
    if metadata.title.is_some()
        || metadata.collections.is_some()
        || metadata.uses.is_some()
        || metadata.body.is_some()
    {
        return None;
    }
    metadata.tags.as_deref()
}

impl MarkdownWrite {
    pub(super) fn new(root: PathBuf, resources_dir: String, library_id: String) -> Self {
        Self {
            root,
            resources_dir,
            library_id,
        }
    }

    fn check_layout(&self, edit: &Edit<'_>) -> Result<(), String> {
        let index = storage::load_index(&self.root, &self.resources_dir)?;
        let entry = index
            .records
            .iter()
            .find(|entry| entry.record.id() == edit.id)
            .ok_or_else(|| format!("Markdown record not found: {}", edit.id))?;
        let path = self.card_path(&entry.source_path)?;
        let card = storage::read_file(&path)?;
        let current = std::str::from_utf8(&card).map_err(|e| e.to_string())?;
        check_card_layout(current, edit).map_err(|e| format!("{}: {e}", entry.source_path))
    }

    fn index_path(&self) -> Result<PathBuf, String> {
        let path = storage::index_path(&self.root, &self.resources_dir)?;
        self.physical_file(path.strip_prefix(&self.root).map_err(|e| e.to_string())?)
    }

    fn card_path(&self, source: &str) -> Result<PathBuf, String> {
        let prefix = format!("{}/records/", self.resources_dir);
        let file = source
            .strip_prefix(&prefix)
            .ok_or("invalid source card path")?;
        if file.contains(['/', '\\', ':', '\0']) || !file.ends_with(".md") {
            return Err("invalid source card filename".into());
        }
        storage::safe_dir(&self.root, &format!("{}/records", self.resources_dir))?;
        self.physical_file(Path::new(source))
    }

    fn physical_file(&self, relative: &Path) -> Result<PathBuf, String> {
        let path = self.root.join(relative);
        let physical = self
            .root
            .canonicalize()
            .map_err(|e| e.to_string())?
            .join(relative);
        let actual = path
            .canonicalize()
            .map_err(|e| format!("existing physical file required {}: {e}", path.display()))?;
        if physical != actual {
            return Err(format!("refusing an aliased file path: {}", path.display()));
        }
        Ok(path)
    }
}

impl WriteAdapter for MarkdownWrite {
    fn library_id(&self) -> &str {
        &self.library_id
    }

    fn capability(&self, operation: &Operation) -> Result<(), String> {
        self.check_layout(&Edit::from_op(operation)?)
    }

    fn prepare(
        &mut self,
        operation: &Operation,
        _source: Option<&Source>,
    ) -> Result<Value, String> {
        serde_json::to_value(self.patch(&Edit::from_op(operation)?)?.plan)
            .map_err(|e| e.to_string())
    }

    fn commit(&mut self, operation: &Operation, plan: &Value) -> Result<(), String> {
        let edit = Edit::from_op(operation)?;
        let plan = checked_plan(&edit, plan)?;
        self.commit_patch(&edit, &plan)
    }

    fn read_back(&mut self, operation: &Operation, plan: &Value) -> Observation {
        self.readback(operation, plan)
    }
}

fn check_card_layout(current: &str, edit: &Edit<'_>) -> Result<(), String> {
    let (record, _) = model::parse(current)?;
    if record.id() != edit.id || !matches!(record, Record::Resource { .. }) {
        return Err("Markdown source card identity is not the requested resource".into());
    }
    // Prove that this source shape is writable, not that its current tags match
    // the request. Expected values are checked per operation, after prior edits.
    let rewritten = tags::rewrite(current, edit.set)?;
    let (after, _) = model::parse(&rewritten)?;
    verify_only_tags_changed(&record, &after, edit.set)
}

fn checked_plan(edit: &Edit<'_>, value: &Value) -> Result<Plan, String> {
    let plan: Plan = serde_json::from_value(value.clone()).map_err(|_| "invalid Markdown plan")?;
    if plan.version != 1 || plan.id != edit.id {
        return Err("Markdown plan binding mismatch".into());
    }
    for fingerprint in [&plan.before, &plan.after] {
        if [&fingerprint.card_sha256, &fingerprint.index_sha256]
            .into_iter()
            .any(|s| {
                s.len() != 64
                    || !s
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            })
        {
            return Err("invalid Markdown plan fingerprint".into());
        }
    }
    Ok(plan)
}

fn verify_only_tags_changed(
    before: &Record,
    after: &Record,
    tags: &[String],
) -> Result<(), String> {
    let mut before = serde_json::to_value(before).map_err(|e| e.to_string())?;
    let mut after_value = serde_json::to_value(after).map_err(|e| e.to_string())?;
    before
        .as_object_mut()
        .ok_or("invalid record")?
        .remove("tags");
    after_value
        .as_object_mut()
        .ok_or("invalid record")?
        .remove("tags");
    if before != after_value || after.tags() != tags {
        return Err("cannot rewrite Markdown without changing unrelated content".into());
    }
    Ok(())
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
