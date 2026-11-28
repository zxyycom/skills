//! Stage source bytes, import once, and verify object identity by readback.

use super::*;
use std::io::{Seek, Write};

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ObjectNote {
    format: String,
    library_id: String,
    key: String,
    #[serde(rename = "ref")]
    reference: String,
    sha256: String,
}

impl Eagle {
    pub(super) fn find_objects(
        &self,
        reg: &Registration,
    ) -> Result<Vec<(Item, ObjectNote)>, String> {
        self.check_path()?;
        let matching =
            self.tagged(OBJECT_TAG)?
                .into_iter()
                .map(|item| {
                    let note = self.decode_object_note(&item)?;
                    Ok((note.key == reg.key || note.reference == reg.reference)
                        .then_some((item, note)))
                })
                .filter_map(Result::transpose)
                .collect();
        self.check_path()?;
        matching
    }

    fn decode_object_note(&self, item: &Item) -> Result<ObjectNote, String> {
        let mut note: ObjectNote =
            serde_json::from_str(item.annotation.as_deref().unwrap_or(""))
                .map_err(|_| "Eagle INVALID_OBJECT: invalid object annotation")?;
        if note.library_id != self.library_id {
            return Err("Eagle WRONG_LIBRARY: object annotation".into());
        }
        if note.format != OBJECT_TAG || note.key.trim().is_empty() || !valid_hash(&note.sha256) {
            return Err("Eagle INVALID_OBJECT: object annotation identity".into());
        }
        note.reference = canonical_ref(&note.reference)?;
        Ok(note)
    }

    fn confirm_object(
        &self,
        id: &str,
        reg: &Registration,
        tags: &[String],
    ) -> Result<Option<Value>, String> {
        let found = self.find_objects(reg)?;
        let (item, note) = match found.as_slice() {
            [] => return Ok(None),
            [entry] => entry,
            _ => return Err("Eagle OBJECT_CONFLICT: duplicate registration matches".into()),
        };
        if !object_matches(item, note, id, reg) || !tags.iter().all(|tag| item.tags.contains(tag)) {
            return Err("Eagle OBJECT_CONFLICT: registered object annotation, ID, or tags".into());
        }
        self.verified_object(id, &reg.sha256)?;
        Ok(Some(
            json!({"itemId":id,"ref":reg.reference,"sha256":reg.sha256}),
        ))
    }

    pub(super) fn verify_registered(
        &self,
        manifest: &Value,
        op: &Operation,
        reg: &Registration,
    ) -> Result<Value, String> {
        let file = exact_file(manifest, &reg.reference)?;
        let id = required(file, "objectId")?;
        verify_file_binding(file, reg)?;
        if reg.fresh {
            return self
                .confirm_object(id, reg, registered_tags(op))?
                .ok_or("Eagle OBJECT_UNVERIFIED: import is not discoverable".into());
        }
        self.verify_existing_note(id, reg)?;
        // TS allowed binding a pre-existing item by explicitly verified hash,
        // without adding a resource tag or annotation to that user-owned item.
        self.verified_object(id, &reg.sha256)?;
        Ok(json!({"itemId":id,"ref":reg.reference,"sha256":reg.sha256}))
    }

    fn verify_existing_note(&self, id: &str, reg: &Registration) -> Result<(), String> {
        match self.find_objects(reg)?.as_slice() {
            [] => Ok(()),
            [(item, note)] if object_matches(item, note, id, reg) => Ok(()),
            _ => Err("Eagle OBJECT_CONFLICT: existing object versus manifest".into()),
        }
    }

    pub(super) fn import_object(
        &self,
        operation: &Operation,
        revision: &str,
        reg: &Registration,
    ) -> Result<String, String> {
        let stage = self.stage_dir()?;
        let path = self.stage_object(stage.path(), reg)?;
        let tags = registered_tags(operation);
        let wire_tags: Vec<_> = tags
            .iter()
            .map(String::as_str)
            .chain([OBJECT_TAG])
            .collect();
        let annotation = self.encode_object_note(reg)?;
        self.check_import_slot(revision, reg)?;
        let id = self.add_item(&path, &wire_tags, &annotation)?;
        poll(|| self.confirm_object(&id, reg, tags)).map_err(|e| {
            format!("Eagle WRITE_UNVERIFIED: object {id}; reconcile before retry: {e}")
        })?;
        Ok(id)
    }

    fn check_import_slot(&self, revision: &str, reg: &Registration) -> Result<(), String> {
        self.preflight_publication(revision)?;
        if !self.find_objects(reg)?.is_empty() {
            return Err(
                "Eagle ORPHAN_OR_REF_CONFLICT: registration appeared after planning".into(),
            );
        }
        self.require_current(revision)
    }

    fn encode_object_note(&self, reg: &Registration) -> Result<String, String> {
        let note = ObjectNote {
            format: OBJECT_TAG.into(),
            library_id: self.library_id.clone(),
            key: reg.key.clone(),
            reference: storage_ref(&reg.reference),
            sha256: reg.sha256.clone(),
        };
        serde_json::to_string(&note).map_err(|e| format!("Eagle object note encoding: {e}"))
    }

    fn stage_object(&self, directory: &Path, reg: &Registration) -> Result<PathBuf, String> {
        let actual = canonical(&reg.source, "registration source")?;
        if within(&actual, &self.library) || !actual.is_file() {
            return Err("Eagle INVALID_SOURCE: registration requires a regular source outside the bound library".into());
        }
        let path = directory.join(&reg.filename);
        let mut staged =
            copy_stage_file(&actual, &path).map_err(|e| format!("Eagle source staging: {e}"))?;
        verify(&mut staged, &reg.sha256).map_err(|e| format!("Eagle SOURCE_CHANGED: {e}"))?;
        Ok(path)
    }
}

fn copy_stage_file(source: &Path, target: &Path) -> io::Result<File> {
    let mut input = File::open(source)?;
    let mut staged = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(target)?;
    io::copy(&mut input, &mut staged)?;
    staged.flush()?;
    staged.rewind()?;
    Ok(staged)
}

fn verify_file_binding(file: &Value, reg: &Registration) -> Result<(), String> {
    if required(file, "registrationKey")? != reg.key || required(file, "sha256")? != reg.sha256 {
        return Err("Eagle OBJECT_CONFLICT: manifest registration identity".into());
    }
    Ok(())
}

fn object_matches(item: &Item, note: &ObjectNote, id: &str, reg: &Registration) -> bool {
    item.id == id
        && note.reference == reg.reference
        && note.key == reg.key
        && note.sha256 == reg.sha256
}
