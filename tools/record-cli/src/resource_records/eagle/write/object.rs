//! Import the private verified batch source once and read back by object ID.

use super::super::service::ObjectNote;
pub(super) use super::super::service::{CardIdentity, CardView};
use super::*;
use crate::source::{self, RelativePath, Root};

#[cfg(test)]
mod original_tests;
mod recovery;
pub(super) use recovery::indexed_filename;

const UNSAFE: &str =
    "Eagle INVALID_SOURCE: registration requires a regular source outside the bound library";

fn source_location(source: &Path) -> Result<(Root, RelativePath), String> {
    let parent = source.parent().ok_or(UNSAFE)?;
    let name = RelativePath::new(source.file_name().ok_or(UNSAFE)?).map_err(|_| UNSAFE)?;
    crate::resource_records::cli::fetch::prepare_directory(parent, false)
        .map_err(|detail| format!("{UNSAFE}: {detail}"))?;
    let root = source::open_root(parent).map_err(|e| format!("{UNSAFE}: {e}"))?;
    Ok((root, name))
}

fn open_single_link_source(root: &Root, name: &RelativePath) -> Result<File, String> {
    let file =
        crate::source::open_resource_file(root, name).map_err(|e| format!("{UNSAFE}: {e}"))?;
    let file = cap_std::fs::File::from_std(file);
    let metadata = file.metadata().map_err(|e| format!("{UNSAFE}: {e}"))?;
    if !crate::resource_records::cli::fetch::single_plain_link(&metadata) {
        return Err(UNSAFE.into());
    }
    Ok(file.into_std())
}

fn registration_tag(reg: &Registration) -> String {
    registration_marker(&reg.key)
}

impl Eagle {
    /// Native import only: never preflight, replace, or publish a fixed index.
    pub(super) fn import_local_object(&self, reg: &Registration) -> Result<String, String> {
        let path = self.verified_registration_source(reg)?;
        let key_tag = registration_tag(reg);
        let annotation = self.encode_object_note(reg)?;
        let id = self.add_item(&path, &[OBJECT_TAG, &key_tag], &annotation)?;
        poll(|| self.confirm_object(&id, reg, &[])).map_err(|e| {
            format!("Eagle WRITE_UNVERIFIED: object {id}; reconcile before retry: {e}")
        })?;
        Ok(id)
    }

    pub(super) fn bind_registration(
        &self,
        manifest: &Value,
        operation: &Operation,
        reg: &mut Registration,
        pending: bool,
    ) -> Result<(), PrepareError> {
        if !reg.fresh {
            return self
                .verify_registered(manifest, operation, reg)
                .map(|_| ())
                .map_err(Into::into);
        }
        let reuse = self.reusable_object(reg, registered_tags(operation), pending)?;
        let locator = reuse.as_deref().unwrap_or(PENDING_OBJECT);
        if resources(manifest)?
            .iter()
            .flat_map(files)
            .any(|file| file["objectId"] == locator)
        {
            return Err(PrepareError::Rejected(
                "Eagle OBJECT_CONFLICT: registration locator is already indexed".into(),
            ));
        }
        reg.reuse = reuse;
        Ok(())
    }

    pub(super) fn verify_version_bindings(
        &self,
        manifest: &Value,
        focus: &str,
    ) -> Result<(), String> {
        let v = edit::version(manifest, &ExactRef::parse(focus)?)?;
        if v.get("pack").is_some() {
            self.verify_pack_targets(manifest, focus)?;
        }
        for file in v
            .get("file")
            .into_iter()
            .chain(projection::array(v, "members"))
        {
            if file["objectId"] != PENDING_OBJECT {
                self.verify_file_binding(file)?;
            }
        }
        Ok(())
    }

    pub(super) fn verify_pack(&self, manifest: &Value, op: &Operation) -> Result<(), String> {
        let Operation::PackCreate { reference, .. } = op else {
            return Ok(());
        };
        self.verify_pack_targets(manifest, reference)
    }

    fn verify_file_binding(&self, file: &Value) -> Result<(), String> {
        self.verified_object(required(file, "objectId")?, required(file, "sha256")?)
            .map(|_| ())
    }

    fn verify_pack_targets(&self, manifest: &Value, reference: &str) -> Result<(), String> {
        for file in pack_targets(manifest, reference)? {
            self.verify_file_binding(file)?;
        }
        Ok(())
    }

    // The marker is set atomically by the import itself. Index publication may
    // fail afterwards; only query this key, not every managed annotation.
    pub(super) fn registration_objects(&self, reg: &Registration) -> Result<Vec<Item>, String> {
        self.check_path()?;
        let items = self.tagged_page(&registration_tag(reg), 2, 0)?;
        self.check_path()?;
        Ok(items)
    }

    pub(super) fn reusable_object(
        &self,
        reg: &Registration,
        tags: &[String],
        pending: bool,
    ) -> Result<Option<String>, PrepareError> {
        let unresolved = |reason: String| {
            if pending {
                PrepareError::Unknown(format!(
                    "Eagle IMPORT_UNCONFIRMED: {reason}; do not reimport"
                ))
            } else {
                PrepareError::Rejected(reason)
            }
        };
        let candidates = self.registration_objects(reg).map_err(&unresolved)?;
        let item = match candidates.as_slice() {
            [] => return Ok(None),
            [item] => item,
            _ => {
                return Err(unresolved(
                    "Eagle OBJECT_CONFLICT: multiple items own the registration key".into(),
                ));
            }
        };
        // Query the identified item again by ID, using the same proof as a
        // fresh import. A tagged hit never authorizes a fallback import.
        if self
            .confirm_object(&item.id, reg, tags)
            .map_err(&unresolved)?
            .is_none()
        {
            return Err(unresolved(
                "Eagle OBJECT_UNVERIFIED: prior import is not discoverable".into(),
            ));
        }
        Ok(Some(item.id.clone()))
    }

    fn decode_object_note(&self, item: &Item) -> Result<ObjectNote, String> {
        ObjectNote::decode(item.annotation.as_deref().unwrap_or(""), &self.library_id)
    }

    fn confirm_object(
        &self,
        id: &str,
        reg: &Registration,
        tags: &[String],
    ) -> Result<Option<Value>, String> {
        self.check_path()?;
        let Some(item) = self.by_id(id)? else {
            return Ok(None);
        };
        recovery::check_marker(&item, reg, true)?;
        let note = self.decode_object_note(&item)?;
        if !object_matches(&item, &note, id, reg) || !has_registration_tags(&item, tags) {
            return Err("Eagle OBJECT_CONFLICT: registered object annotation, ID, or tags".into());
        }
        let basename = self.verified_object(&item.id, &reg.sha256)?;
        note.verify_original_name(Path::new(&basename), &reg.filename)?;
        self.check_path()?;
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
        let filename = indexed_filename(manifest, file)?;
        if reg.fresh && filename.is_none() {
            return self
                .confirm_object(id, reg, registered_tags(op))?
                .ok_or("Eagle OBJECT_UNVERIFIED: import is not discoverable".into());
        }
        self.verify_indexed_object(id, filename, reg)?;
        Ok(json!({"itemId":id,"ref":reg.reference,"sha256":reg.sha256}))
    }

    pub(super) fn import_object(
        &self,
        operation: &Operation,
        revision: &str,
        reg: &Registration,
    ) -> Result<String, String> {
        let path = self.verified_registration_source(reg)?;
        let tags = registered_tags(operation);
        let key_tag = registration_tag(reg);
        let wire_tags: Vec<_> = tags
            .iter()
            .map(String::as_str)
            .chain([OBJECT_TAG, key_tag.as_str()])
            .collect();
        let annotation = self.encode_object_note(reg)?;
        self.preflight_publication(revision)?;
        let id = self.add_item(&path, &wire_tags, &annotation)?;
        poll(|| self.confirm_object(&id, reg, tags)).map_err(|e| {
            format!("Eagle WRITE_UNVERIFIED: object {id}; reconcile before retry: {e}")
        })?;
        Ok(id)
    }

    pub(super) fn verified_registration_source(
        &self,
        reg: &Registration,
    ) -> Result<PathBuf, String> {
        let (path, mut file) = self.open_registration_source(&reg.source)?;
        verify(&mut file, &reg.sha256).map_err(|e| format!("Eagle SOURCE_CHANGED: {e}"))?;
        Ok(path)
    }

    fn open_registration_source(&self, source: &Path) -> Result<(PathBuf, File), String> {
        let source = library_binding(source).map_err(|_| UNSAFE)?;
        if within(&source, &self.library) {
            return Err(UNSAFE.into());
        }
        let (root, name) = source_location(&source)?;
        let path = root.path().join(name.as_path());
        if within(&path, &self.library) || library_binding(&path)? != source {
            return Err(UNSAFE.into());
        }
        Ok((path, open_single_link_source(&root, &name)?))
    }

    fn encode_object_note(&self, reg: &Registration) -> Result<String, String> {
        let note = ObjectNote {
            format: OBJECT_TAG.into(),
            library_id: self.library_id.clone(),
            key: reg.key.clone(),
            reference: storage_ref(&reg.reference),
            sha256: reg.sha256.clone(),
            filename: Some(reg.filename.clone()),
            request_hash: reg.request_hash.clone(),
            versions: None,
        };
        serde_json::to_string(&note).map_err(|e| format!("Eagle object note encoding: {e}"))
    }
}

fn verify_file_binding(file: &Value, reg: &Registration) -> Result<(), String> {
    if required(file, "registrationKey")? != reg.key || required(file, "sha256")? != reg.sha256 {
        return Err("Eagle OBJECT_CONFLICT: manifest registration identity".into());
    }
    Ok(())
}

fn has_registration_tags(item: &Item, tags: &[String]) -> bool {
    item.tags.iter().any(|tag| tag == OBJECT_TAG) && tags.iter().all(|tag| item.tags.contains(tag))
}

fn object_matches(item: &Item, note: &ObjectNote, id: &str, reg: &Registration) -> bool {
    item.id == id
        && item.is_deleted != Some(true)
        && note.reference == reg.reference
        && note.key == reg.key
        && note.sha256 == reg.sha256
        && (reg.request_hash.is_none() || note.request_hash == reg.request_hash)
}
