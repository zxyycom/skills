//! Import the private verified batch source once and read back by object ID.

use super::*;

const REGISTRATION_TAG_PREFIX: &str = "rr-registration-";

use super::super::service::ObjectNote;
pub(super) use super::super::service::{CardIdentity, CardView};

pub(super) fn is_registration_tag(tag: &str) -> bool {
    tag.get(..REGISTRATION_TAG_PREFIX.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(REGISTRATION_TAG_PREFIX))
}

fn registration_tag(reg: &Registration) -> String {
    format!("{REGISTRATION_TAG_PREFIX}{}", sha(reg.key.as_bytes()))
}

impl Eagle {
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
        let note = self.decode_object_note(&item)?;
        if !object_matches(&item, &note, id, reg) || !has_registration_tags(&item, reg, tags) {
            return Err("Eagle OBJECT_CONFLICT: registered object annotation, ID, or tags".into());
        }
        let (mut original, path) = self.original_with_path(&item, true)?;
        verify(&mut original, &reg.sha256)?;
        note.verify_original_name(&path, &reg.filename)?;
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
        if reg.fresh {
            return self
                .confirm_object(id, reg, registered_tags(op))?
                .ok_or("Eagle OBJECT_UNVERIFIED: import is not discoverable".into());
        }
        self.verify_existing_object(id, reg)?;
        Ok(json!({"itemId":id,"ref":reg.reference,"sha256":reg.sha256}))
    }

    // An explicitly indexed user-owned item may not have a managed note.
    fn verify_existing_object(&self, id: &str, reg: &Registration) -> Result<(), String> {
        self.check_path()?;
        let item = self.by_id(id)?.ok_or("Eagle ITEM_NOT_FOUND: object")?;
        if item.is_deleted == Some(true) {
            return Err("Eagle ITEM_NOT_FOUND: deleted object".into());
        }
        if item.tags.iter().any(|tag| tag == OBJECT_TAG)
            && !object_matches(&item, &self.decode_object_note(&item)?, id, reg)
        {
            return Err("Eagle OBJECT_CONFLICT: existing object versus manifest".into());
        }
        verify(&mut self.original(&item, &reg.sha256)?, &reg.sha256)?;
        self.check_path()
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
        let path = canonical(&reg.source, "registration source")?;
        if within(&path, &self.library) || !path.is_file() {
            return Err("Eagle INVALID_SOURCE: registration requires a regular source outside the bound library".into());
        }
        verify(
            &mut File::open(&path).map_err(|e| format!("Eagle source: {e}"))?,
            &reg.sha256,
        )
        .map_err(|e| format!("Eagle SOURCE_CHANGED: {e}"))?;
        Ok(path)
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

fn has_registration_tags(item: &Item, reg: &Registration, tags: &[String]) -> bool {
    item.tags.contains(&registration_tag(reg))
        && item.tags.iter().any(|tag| tag == OBJECT_TAG)
        && tags.iter().all(|tag| item.tags.contains(tag))
}

fn object_matches(item: &Item, note: &ObjectNote, id: &str, reg: &Registration) -> bool {
    item.id == id
        && item.is_deleted != Some(true)
        && note.reference == reg.reference
        && note.key == reg.key
        && note.sha256 == reg.sha256
        && (reg.request_hash.is_none() || note.request_hash == reg.request_hash)
}
