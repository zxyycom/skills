//! The fixed item carries its own integrity envelope, not a mutable pointer.

use super::{
    super::http::{IndexReplacement, Replacement},
    *,
};
use crate::resource_records::byte_copy::digest_copy;
use serde_json::value::RawValue;

const FORMAT: &str = "resource-records-fixed-index-v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<'a> {
    format: String,
    sha256: String,
    #[serde(borrow)]
    payload: &'a RawValue,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Payload {
    item_id: Option<String>,
    parent: Value,
    seed_tag: Option<String>,
    manifest: Value,
}

impl Payload {
    fn check_identity(&self, id: &str) -> Result<(), String> {
        let identity_matches = if self.parent.is_null() {
            self.item_id.is_none() || self.item_id.as_deref() == Some(id)
        } else {
            self.item_id.as_deref() == Some(id)
        };
        if !identity_matches
            || self
                .seed_tag
                .as_deref()
                .is_some_and(|tag| !valid_trial_seed(tag))
        {
            return Err("Eagle INVALID_INDEX: fixed item identity mismatch".into());
        }
        Ok(())
    }
}

impl Eagle {
    pub(super) fn fixed_current(&self, id: &str) -> Result<Loaded, String> {
        // A replace can temporarily hide the item/file or make it unreadable.
        // Never fall back to the mirror (nor to a legacy pointer).
        for _ in 0..2 {
            match self.read_fixed(id) {
                Err(e) if e.starts_with("Eagle INDEX_UNAVAILABLE:") => {
                    thread::sleep(Duration::from_millis(50));
                }
                result => return result,
            }
        }
        self.read_fixed(id)
    }

    fn read_fixed(&self, id: &str) -> Result<Loaded, String> {
        self.check_path()?;
        let item = self
            .by_id(id)?
            .ok_or("Eagle INDEX_UNAVAILABLE: fixed item missing")?;
        let mut bytes = Vec::new();
        self.original_for_verification(&item, true)
            .map_err(|e| format!("Eagle INDEX_UNAVAILABLE: {e}"))?
            .take(MAX_INDEX + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Eagle INDEX_UNAVAILABLE: {e}"))?;
        let loaded = self.decode_fixed(id, bytes)?;
        if loaded
            .seed_tag
            .as_ref()
            .is_some_and(|tag| !item.tags.contains(tag))
            || self
                .fixed_trial_seed
                .as_ref()
                .is_some_and(|tag| loaded.seed_tag.as_ref() != Some(tag))
        {
            return Err(
                "Eagle INDEX_CONFLICT: fixed item does not match the trial seed binding".into(),
            );
        }
        self.check_path()?;
        Ok(loaded)
    }

    fn decode_fixed(&self, id: &str, bytes: Vec<u8>) -> Result<Loaded, String> {
        if bytes.len() as u64 > MAX_INDEX {
            return Err("Eagle INVALID_INDEX: fixed index exceeds size limit".into());
        }
        let envelope: Envelope<'_> = serde_json::from_slice(&bytes)
            .map_err(|_| "Eagle INVALID_INDEX: malformed fixed index envelope")?;
        if envelope.format != FORMAT {
            return Err("Eagle INVALID_INDEX: fixed index format".into());
        }
        if sha(envelope.payload.get().as_bytes()) != envelope.sha256 {
            return Err("Eagle FINGERPRINT_MISMATCH: fixed index payload".into());
        }
        let payload: Payload = serde_json::from_str(envelope.payload.get())
            .map_err(|_| "Eagle INVALID_INDEX: malformed fixed index payload")?;
        payload.check_identity(id)?;
        let doc = Document {
            format: SNAPSHOT_FORMAT.into(),
            parent: payload.parent,
            manifest: payload.manifest,
        };
        doc.validate(&self.library_id)?;
        Ok(Loaded {
            manifest: doc.manifest,
            revision: sha(&bytes),
            item_id: id.into(),
            bytes,
            seed_tag: payload.seed_tag,
        })
    }

    pub(super) fn fixed_preflight(&self, id: &str, expected: &str) -> Result<(), String> {
        self.ensure_replacement_enabled()?;
        self.hold_fixed_writer()?;
        self.check_fixed_revision(id, expected)
    }

    pub(super) fn check_fixed_revision(&self, id: &str, expected: &str) -> Result<(), String> {
        self.read_expected(id, expected).map(|_| ())
    }

    fn read_expected(&self, id: &str, expected: &str) -> Result<Loaded, String> {
        let loaded = self.fixed_current(id)?;
        if loaded.revision != expected {
            return Err("Eagle STALE_INDEX: fixed index changed".into());
        }
        Ok(loaded)
    }

    fn ensure_replacement_enabled(&self) -> Result<(), String> {
        if !self.transport.can_replace_index() {
            return Err("Eagle UNSUPPORTED: fixed index replacement is disabled without an explicitly bound companion service".into());
        }
        Ok(())
    }

    pub(super) fn publish_fixed(
        &self,
        id: &str,
        expected: &str,
        manifest: &Value,
        offered_revision: &mut Option<String>,
    ) -> Result<(), crate::resource_records::batch::CommitError> {
        self.ensure_replacement_enabled()?;
        self.hold_fixed_writer()?;
        let current = self.read_expected(id, expected)?;
        if current.manifest["schemaVersion"] == 2 && manifest["schemaVersion"] != 2 {
            return Err("Eagle INVALID_INDEX: fixed manifest downgrade refused"
                .to_owned()
                .into());
        }
        let seed = current.seed_tag.as_deref();
        let next = self.decode_fixed(id, encode_fixed(Some(id), Some(expected), seed, manifest))?;
        self.project(&next)?;
        let (_stage, path) = self.stage_fixed(&next)?;
        self.check_fixed_revision(id, expected)?;
        *offered_revision = Some(next.revision.clone());
        let submission = self.transport.replace_index(IndexReplacement {
            library: &self.library,
            id,
            prior: expected,
            next: &next.revision,
            seed,
            source: &path,
        });
        self.confirm_fixed_replacement(id, expected, &next.revision, submission)
    }

    fn stage_fixed(&self, next: &Loaded) -> Result<(tempfile::TempDir, PathBuf), String> {
        let stage = self.stage_dir()?;
        let path = stage.path().join("fixed-index.json");
        fs::write(&path, &next.bytes).map_err(|e| format!("Eagle index stage: {e}"))?;
        let mut staged = File::open(&path).map_err(|e| format!("Eagle index stage: {e}"))?;
        let digest = digest_copy(&mut staged, &mut io::sink())
            .map_err(|e| format!("Eagle index stage: {e}"))?;
        if digest != next.revision {
            return Err("Eagle FINGERPRINT_MISMATCH: staged index bytes".into());
        }

        Ok((stage, path))
    }

    fn observe_fixed_replacement(
        &self,
        id: &str,
        expected: &str,
        submission: &Replacement,
    ) -> Result<Loaded, String> {
        let mut delay = Duration::from_millis(50);
        loop {
            let observed = self.fixed_current(id);
            let Replacement::Submitted(pending) = submission else {
                return observed;
            };
            let waiting = match &observed {
                Ok(state) => state.revision == expected,
                Err(e) => e.starts_with("Eagle INDEX_UNAVAILABLE:"),
            };
            let remaining = pending.until.saturating_duration_since(Instant::now());
            if !waiting || remaining.is_zero() {
                return observed;
            }
            thread::sleep(delay.min(remaining));
            delay = (delay * 2).min(Duration::from_millis(750));
        }
    }

    fn confirm_fixed_replacement(
        &self,
        id: &str,
        expected: &str,
        next: &str,
        submission: Replacement,
    ) -> Result<(), crate::resource_records::batch::CommitError> {
        use crate::resource_records::batch::CommitError;
        match self.observe_fixed_replacement(id, expected, &submission) {
            Ok(observed) if observed.revision == next => Ok(()),
            Ok(observed) if observed.revision == expected && matches!(submission, Replacement::Rejected) => {
                Err(CommitError::NotApplied("Eagle WRITE_NOT_APPLIED: replacement rejected; verified prior index".into()))
            }
            Ok(observed) if observed.revision == expected && matches!(submission, Replacement::NotInvoked) => {
                Err(CommitError::NotApplied("Eagle WRITE_NOT_APPLIED: companion did not invoke replaceFile; verified prior index".into()))
            }
            observation => Err(CommitError::Unknown(format!(
                "Eagle WRITE_OUTCOME_UNKNOWN: fixed item {id}; reconcile before retry; expected {}; observed {}",
                next,
                match observation {
                    Ok(loaded) => loaded.revision,
                    Err(reason) => reason,
                }
            ))),
        }
    }
}

pub(in crate::resource_records::eagle) fn valid_trial_seed(tag: &str) -> bool {
    tag.starts_with("rr-fixed-trial-seed-resource-records-eagle-") && valid_item_id(tag)
}

pub(super) fn encode_fixed(
    id: Option<&str>,
    parent: Option<&str>,
    seed: Option<&str>,
    manifest: &Value,
) -> Vec<u8> {
    let payload =
        json!({"itemId":id,"parent":parent,"seedTag":seed,"manifest":manifest}).to_string();
    format!(
        r#"{{"format":"{FORMAT}","sha256":"{}","payload":{payload}}}"#,
        sha(payload.as_bytes())
    )
    .into_bytes()
}
