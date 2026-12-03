//! Refuse to erase legacy identity facts not already durable in the confirmed snapshot.
use super::*;

const HANDOFF: &str = "Eagle DISPLAY_IDENTITY_UNPRESERVED: retain the old annotation; reconcile the direct binding and durable import receipt before updating it";

pub(super) fn from_binding(id: &str, file: &Value) -> Result<CardIdentity, String> {
    if file.get("target").is_some()
        || file.get("itemId").is_some_and(|item| item != id)
        || [write::PENDING_OBJECT, "RR-UNBOUND-"]
            .iter()
            .any(|placeholder| id.starts_with(placeholder))
    {
        return Err(HANDOFF.into());
    }
    let filename = file
        .get("filename")
        .map(|name| name.as_str().map(str::to_owned).ok_or(HANDOFF))
        .transpose()?;
    let identity = CardIdentity {
        item_id: id.into(),
        origin_ref: canonical_ref(required(file, "originRef")?)?,
        key: required(file, "registrationKey")?.into(),
        sha256: required(file, "sha256")?.into(),
        filename,
    };
    identity.check()?;
    Ok(identity)
}

fn is_technical_tag(tag: &str) -> bool {
    tag.eq_ignore_ascii_case(OBJECT_TAG) || is_registration_tag(tag)
}

fn is_index_tag(tag: &str) -> bool {
    [RECORD_TAG, HEAD_TAG, REVISION_TAG]
        .iter()
        .any(|known| tag.eq_ignore_ascii_case(known))
        || index::reserved_slot_tag(tag)
        || tag.to_ascii_lowercase().starts_with("rr-fixed-")
}

pub(super) fn technical_tags(item: &Item) -> Result<Vec<String>, String> {
    if item.tags.iter().any(|tag| is_index_tag(tag))
        || item
            .tags
            .iter()
            .filter(|t| is_registration_tag(t))
            .nth(1)
            .is_some()
    {
        return Err("Eagle DISPLAY_CONFLICT: incompatible technical identity on bound item".into());
    }
    Ok(item
        .tags
        .iter()
        .filter(|tag| is_technical_tag(tag))
        .cloned()
        .collect())
}

pub(super) fn matches_marker(technical: &[String], binding: &CardIdentity) -> bool {
    // Hash only the registration key for the existing metadata marker,
    // never the original or its path.
    technical
        .iter()
        .find(|tag| is_registration_tag(tag))
        .is_none_or(|tag| tag == &registration_marker(&binding.key))
}

pub(super) fn valid_target_tags(tags: &[String], live: &Item) -> bool {
    let technical_count = |tags: &[String]| tags.iter().filter(|t| is_technical_tag(t)).count();
    technical_count(tags) == technical_count(&live.tags) && !tags.iter().any(|t| is_index_tag(t))
}

pub(super) fn same_technical_tags(before: &Item, after: &Item) -> bool {
    fn tags(item: &Item) -> BTreeSet<&str> {
        item.tags
            .iter()
            .map(String::as_str)
            .filter(|tag| is_technical_tag(tag))
            .collect()
    }
    tags(before) == tags(after)
}

pub(super) fn check_handoff(
    manifest: &Value,
    live: &Item,
    bindings: &[&CardIdentity],
) -> Result<(), String> {
    let Some(raw) = live.annotation.as_deref() else {
        return Ok(());
    };
    // Only inspect positively recognizable legacy envelopes. Human Markdown
    // (including headings and JSON-looking text) is never a recovery source.
    let recognized = match serde_json::from_str::<Value>(raw) {
        Ok(value) => value["format"]
            .as_str()
            .is_some_and(|format| format.starts_with("resource-next-object-")),
        Err(_) => raw.trim_start().starts_with('{') && raw.contains(OBJECT_TAG),
    };
    if !recognized {
        return Ok(());
    }
    let library = required(manifest, "libraryId")?;
    let note = ObjectNote::decode(raw, library).map_err(|_| HANDOFF)?;
    if bindings
        .iter()
        .any(|binding| has_durable_identity(manifest, binding, &note))
    {
        Ok(())
    } else {
        Err(HANDOFF.into())
    }
}

fn has_durable_identity(manifest: &Value, binding: &CardIdentity, note: &ObjectNote) -> bool {
    if note.key != binding.key || note.sha256 != binding.sha256 {
        return false;
    }
    let needs_receipt = note.reference != binding.origin_ref
        || note.request_hash.is_some()
        || (note.filename.is_some() && binding.filename.is_none());
    let receipt = needs_receipt
        .then(|| request_receipt(manifest, binding, note))
        .flatten();
    let filename = binding
        .filename
        .as_deref()
        .or_else(|| receipt.and_then(|r| r["import"]["filename"].as_str()));
    (!needs_receipt || receipt.is_some())
        && note
            .filename
            .as_deref()
            .is_none_or(|name| filename == Some(name))
}

fn request_receipt<'a>(
    manifest: &'a Value,
    binding: &CardIdentity,
    note: &ObjectNote,
) -> Option<&'a Value> {
    let library = manifest["libraryId"].as_str()?;
    let version = ExactRef::parse(&binding.origin_ref).ok()?.version_ref();
    let mut matches = manifest["receipts"]
        .as_object()?
        .iter()
        .filter(|(request_id, receipt)| {
            let key = format!(
                "resource-next:request:v2:{}",
                sha(json!([library, request_id]).to_string().as_bytes())
            );
            if key != binding.key
                || !receipt["requestHash"].as_str().is_some_and(valid_hash)
                || note
                    .request_hash
                    .as_ref()
                    .is_some_and(|hash| receipt["requestHash"] != *hash)
                || receipt["summary"]["ref"] != version
            {
                return false;
            }
            receipt_binds_item(receipt, binding, note)
        })
        .map(|(_, receipt)| receipt);
    matches.next().filter(|_| matches.next().is_none())
}

fn receipt_binds_item(receipt: &Value, binding: &CardIdentity, note: &ObjectNote) -> bool {
    let import = &receipt["import"];
    let same_ref = note.reference == binding.origin_ref;
    if import.is_null() {
        // Pre-change receipt: the origin binding + request-scoped key and
        // the receipt's item association already preserve the hash.
        return same_ref
            && receipt["cardIds"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|id| id == &binding.item_id));
    }
    import_binds_item(import, binding, note)
}

fn import_binds_item(import: &Value, binding: &CardIdentity, note: &ObjectNote) -> bool {
    let same_ref = note.reference == binding.origin_ref;
    // Auto allocation can move the final summary ref after the import.
    // The import receipt must link a moved binding back to the exact old ref.
    // Older receipts without observedRef can only support an unchanged ref.
    let observed_matches = match import.get("observedRef") {
        Some(reference) => reference
            .as_str()
            .and_then(|text| canonical_ref(text).ok())
            .is_some_and(|reference| reference == note.reference),
        None => same_ref,
    };
    // For a moved ref, the original name must also agree with the binding
    // or the note, whichever carries it.
    observed_matches
        && (same_ref || binding.filename.is_some() || note.filename.is_some())
        && import["itemId"] == binding.item_id
        && import["registrationKey"] == binding.key
        && import["sha256"] == binding.sha256
        && original_name_matches(&import["filename"], binding.filename.as_deref())
}

fn original_name_matches(import: &Value, bound: Option<&str>) -> bool {
    import.as_str().is_some_and(|name| {
        !name.trim().is_empty()
            && !name.contains(['/', '\\', '\0'])
            && bound.is_none_or(|bound| bound == name)
    })
}
