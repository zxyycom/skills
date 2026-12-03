//! With durable same-library identity, verify the original without interpreting display text.
use super::*;

/// A committed request can supply the original input name missing in a legacy
/// direct binding. The receipt's final version owns the binding; observedRef
/// describes the import attempt and can differ after auto allocation moves.
pub(in crate::resource_records::eagle::write) fn indexed_filename<'a>(
    manifest: &'a Value,
    file: &'a Value,
) -> Result<Option<&'a str>, String> {
    let name = file["filename"].as_str();
    let Some(key) = required(file, "registrationKey")?.strip_prefix("resource-next:request:v2:")
    else {
        return Ok(name);
    };
    let library = required(manifest, "libraryId")?;
    let origin = file["originRef"]
        .as_str()
        .map_or_else(|| required(file, "ref"), Ok)?;
    let version = ExactRef::parse(origin)?.version_ref();
    let Some((_, receipt)) = manifest["receipts"]
        .as_object()
        .into_iter()
        .flatten()
        .find(|(id, _)| sha(json!([library, id]).to_string().as_bytes()) == key)
    else {
        return Ok(name);
    };
    let Some(import) = receipt.get("import") else {
        return Ok(name);
    };
    checked_import_name(receipt, import, file, &version, name)
}

fn checked_import_name<'a>(
    receipt: &Value,
    import: &'a Value,
    file: &Value,
    version: &str,
    name: Option<&str>,
) -> Result<Option<&'a str>, String> {
    let receipt_name = import["filename"]
        .as_str()
        .filter(|name| !name.trim().is_empty());
    if receipt["summary"]["ref"] != version
        || import["itemId"] != file["objectId"]
        || import["registrationKey"] != file["registrationKey"]
        || import["sha256"] != file["sha256"]
        || !import["observedRef"]
            .as_str()
            .is_some_and(|text| ExactRef::parse(text).is_ok())
        || receipt_name.is_none()
        || name.is_some_and(|name| Some(name) != receipt_name)
    {
        return Err(
            "Eagle OBJECT_CONFLICT: committed receipt does not match the indexed original".into(),
        );
    }
    Ok(receipt_name)
}

impl Eagle {
    /// The caller has checked an independent confirmed receipt against the request
    /// while holding that registration's claim. A competing marker is still a conflict.
    pub(in crate::resource_records::eagle::write) fn verify_import_receipt(
        &self,
        id: &str,
        reg: &Registration,
    ) -> Result<(), String> {
        let items = self.registration_objects(reg)?;
        if !matches!(items.as_slice(), [item] if item.id == id) {
            return Err("Eagle OBJECT_CONFLICT: registration key no longer identifies the confirmed item ID".into());
        }
        self.verify_durable_original(id, &reg.filename, reg, true)
    }

    /// The exact local manifest binding has already supplied the item ID, key and digest.
    pub(in crate::resource_records::eagle::write) fn verify_indexed_object(
        &self,
        id: &str,
        filename: Option<&str>,
        reg: &Registration,
    ) -> Result<(), String> {
        if let Some(filename) = filename {
            return self.verify_durable_original(id, filename, reg, false);
        }
        self.verify_legacy_indexed_name(id, reg)
    }

    fn verify_durable_original(
        &self,
        id: &str,
        filename: &str,
        reg: &Registration,
        require_marker: bool,
    ) -> Result<(), String> {
        check_filename(filename, reg)?;
        let item = self.bound_registration_item(id)?;
        check_marker(&item, reg, require_marker)?;
        // The stream basename can change with the Eagle user's display name.
        // Only the durable evidence is authoritative for the original input name.
        self.verified_object(id, &reg.sha256)?;
        self.check_path()
    }

    fn verify_legacy_indexed_name(&self, id: &str, reg: &Registration) -> Result<(), String> {
        let item = self.bound_registration_item(id)?;
        check_marker(&item, reg, false)?;
        let note = item
            .tags
            .iter()
            .any(|tag| tag == OBJECT_TAG)
            .then(|| self.decode_object_note(&item))
            .transpose()?;
        if note
            .as_ref()
            .is_some_and(|note| !object_matches(&item, note, id, reg))
        {
            return Err("Eagle OBJECT_CONFLICT: existing object versus manifest".into());
        }
        let basename = self.verified_object(id, &reg.sha256)?;
        check_filename(
            note.as_ref()
                .and_then(|note| note.filename.as_deref())
                .unwrap_or(&basename),
            reg,
        )?;
        self.check_path()
    }

    fn bound_registration_item(&self, id: &str) -> Result<Item, String> {
        self.check_path()?;
        self.by_id(id)?
            .filter(|item| item.id == id && item.is_deleted != Some(true))
            .ok_or_else(|| "Eagle ITEM_NOT_FOUND: registered original".into())
    }
}

fn check_filename(filename: &str, reg: &Registration) -> Result<(), String> {
    if filename != reg.filename {
        return Err(
            "Eagle ORIGINAL_NAME_MISMATCH: cannot verify the requested original filename".into(),
        );
    }
    Ok(())
}

pub(super) fn check_marker(item: &Item, reg: &Registration, required: bool) -> Result<(), String> {
    let mut markers = item.tags.iter().filter(|tag| is_registration_tag(tag));
    let matches = match markers.next() {
        Some(marker) => *marker == registration_tag(reg) && markers.next().is_none(),
        None => !required,
    };
    if !matches {
        return Err(
            "Eagle OBJECT_CONFLICT: registered original has a different or ambiguous key marker"
                .into(),
        );
    }
    Ok(())
}
