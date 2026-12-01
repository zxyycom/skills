//! Exact, replayable display CAS. The receipt contains no physical paths.

use super::super::projection::canonical_ref;
use super::*;
use crate::resource_records::projection::ExactRef;
use serde::Serialize;

// Application limits, not a claim about the maximum accepted by Eagle.
const NOTE_LIMIT: usize = 256 * 1024;
const CONFLICT: &str = "Eagle DISPLAY_CONFLICT: managed card differs from expected state";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::resource_records::eagle) struct CardIdentity {
    pub item_id: String,
    pub origin_ref: String,
    pub key: String,
    pub sha256: String,
    pub filename: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(in crate::resource_records::eagle) struct CardView {
    pub title: String,
    pub versions: Vec<Value>,
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Display {
    title: String,
    annotation: String,
}

struct LiveCard {
    display: Display,
    note: Value,
    tagged: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Plan {
    library_id: String,
    registration_tagged: bool,
    identity: CardIdentity,
    expected: Display,
    target: Display,
}

impl Plan {
    fn bound_display<'a>(&self, live: &'a LiveCard) -> Result<&'a Display, String> {
        if self.registration_tagged != live.tagged {
            return Err(CONFLICT.into());
        }
        Ok(&live.display)
    }

    // Only the exact expected state may advance. A third state must not be
    // treated as a pending write, either before saving or during readback.
    fn at_target(&self, live: &LiveCard) -> Result<bool, String> {
        let observed = self.bound_display(live)?;
        if observed == &self.target {
            Ok(true)
        } else if observed == &self.expected {
            Ok(false)
        } else {
            Err(CONFLICT.into())
        }
    }
}

impl CardIdentity {
    fn verify_note_identity(
        &self,
        n: &ObjectNote,
        value: &Value,
        original: Option<&Path>,
    ) -> Result<(), String> {
        if n.key != self.key
            || n.reference != canonical_ref(&self.origin_ref)?
            || n.sha256 != self.sha256
            || (value.get("filename").is_some() && n.filename != self.filename)
        {
            return Err(CONFLICT.into());
        }
        // Only live reads can prove a missing legacy filename.
        if let (Some(path), Some(name)) = (original, self.filename.as_deref()) {
            n.verify_original_name(path, name)?;
        }
        Ok(())
    }

    fn check(&self) -> Result<(), String> {
        canonical_ref(&self.origin_ref)?;
        if !valid_item_id(&self.item_id)
            || self.key.trim().is_empty()
            || !valid_hash(&self.sha256)
            || self
                .filename
                .as_ref()
                .is_some_and(|f| f.is_empty() || f.contains(['/', '\\', '\0']))
        {
            return Err("Eagle INVALID_OBJECT: managed card identity".into());
        }
        Ok(())
    }

    fn check_tags(&self, tags: &[String]) -> Result<bool, String> {
        let marker = format!("rr-registration-{}", sha(self.key.as_bytes()));
        let mut keys = tags
            .iter()
            .filter(|t| t.to_ascii_lowercase().starts_with("rr-registration-"));
        // Original TS imports have the object tag and five-field note only.
        let registration = keys.next();
        let key_ok = match registration {
            Some(key) => key == &marker && keys.next().is_none(),
            None => self.filename.is_none(),
        };
        if key_ok
            && tags.iter().any(|t| t == OBJECT_TAG)
            && !tags.iter().any(|t| {
                [RECORD_TAG, HEAD_TAG, REVISION_TAG]
                    .iter()
                    .any(|reserved| t.eq_ignore_ascii_case(reserved))
                    || index::reserved_slot_tag(t)
                    || t.to_ascii_lowercase().starts_with("rr-fixed-trial-seed-")
            })
        {
            Ok(registration.is_some())
        } else {
            Err(CONFLICT.into())
        }
    }

    fn known_initial_title(&self, title: &str, legacy: bool) -> bool {
        let registered_id = (legacy || self.filename.is_none())
            && ExactRef::parse(&self.origin_ref).is_ok_and(|r| r.resource == title);
        registered_id
            || self.filename.as_deref().is_some_and(|f| {
                f == title || Path::new(f).file_stem().and_then(|s| s.to_str()) == Some(title)
            })
    }
}

fn parse_note(
    raw: &str,
    library: &str,
    id: &CardIdentity,
    original: Option<&Path>,
) -> Result<Value, String> {
    if raw.len() > NOTE_LIMIT {
        return Err("Eagle DISPLAY_CAPACITY: annotation".into());
    }
    let n = ObjectNote::decode(raw, library)?;
    let value: Value = serde_json::from_str(raw).map_err(|_| CONFLICT)?;
    id.verify_note_identity(&n, &value, original)?;
    if (value.get("versions").is_some() && n.versions.is_none())
        || (value.get("requestHash").is_some() && n.request_hash.is_none())
    {
        return Err(CONFLICT.into());
    }
    Ok(value)
}

fn display(note: &Value, view: &CardView) -> Result<Display, String> {
    if view.title.trim().is_empty()
        || view.title.chars().any(char::is_control)
        || view.title.encode_utf16().count() > 255
        || view.versions.is_empty()
    {
        return Err(
            "Eagle DISPLAY_CAPACITY: empty/invalid display or title exceeds 255 UTF-16 units"
                .into(),
        );
    }
    let mut next = note.clone();
    next["versions"] = json!(view.versions);
    let annotation = next.to_string();
    if annotation.len() > NOTE_LIMIT {
        return Err("Eagle DISPLAY_CAPACITY: annotation exceeds 256 KiB".into());
    }
    Ok(Display {
        title: view.title.clone(),
        annotation,
    })
}

impl Eagle {
    pub(in crate::resource_records::eagle) fn check_card_capacity(
        &self,
        id: &CardIdentity,
        view: &CardView,
    ) -> Result<(), String> {
        if self.fixed_trial {
            return Err(
                "Eagle UNSUPPORTED: the fixed-index replace trial cannot sync media displays"
                    .into(),
            );
        }
        id.check()?;
        let note = json!({"format":OBJECT_TAG,"libraryId":self.library_id,"key":id.key,
            "ref":id.origin_ref,"sha256":id.sha256,"filename":id.filename,"requestHash":"f".repeat(64)});
        display(&note, view).map(|_| ())
    }

    fn live_media_item(&self, id: &CardIdentity) -> Result<Item, String> {
        id.check()?;
        if self.fixed_index_id.as_deref() == Some(&id.item_id) {
            return Err("Eagle DISPLAY_CONFLICT: fixed index is not a media card".into());
        }
        self.check_path()?;
        let item = self.by_id(&id.item_id)?.ok_or(CONFLICT)?;
        if item.is_deleted == Some(true) {
            return Err(CONFLICT.into());
        }
        Ok(item)
    }

    fn read_card(&self, id: &CardIdentity) -> Result<LiveCard, String> {
        let item = self.live_media_item(id)?;
        let tagged = id.check_tags(&item.tags)?;
        let raw = item.annotation.as_deref().ok_or(CONFLICT)?;
        let (mut original, path) = self.original_with_path(&item, true)?;
        let note = parse_note(raw, &self.library_id, id, Some(&path))?;
        verify(&mut original, &id.sha256)?;
        self.check_path()?;
        Ok(LiveCard {
            display: Display {
                title: item.name.ok_or(CONFLICT)?,
                annotation: raw.into(),
            },
            note,
            tagged,
        })
    }

    pub(in crate::resource_records::eagle) fn preflight_card(
        &self,
        identity: &CardIdentity,
        previous: Option<&CardView>,
        target: &CardView,
    ) -> Result<Value, String> {
        self.check_card_capacity(identity, target)?;
        let live = self.read_card(identity)?;
        let target = display(&live.note, target)?;
        self.check_card_history(identity, previous, &live, &target)?;
        serde_json::to_value(Plan {
            library_id: self.library_id.clone(),
            registration_tagged: live.tagged,
            identity: identity.clone(),
            expected: live.display,
            target,
        })
        .map_err(|e| e.to_string())
    }

    fn check_card_history(
        &self,
        identity: &CardIdentity,
        previous: Option<&CardView>,
        live: &LiveCard,
        target: &Display,
    ) -> Result<(), String> {
        // If this card has a published CAS plan we know its exact raw
        // annotation. Do not re-adopt a manually stripped or edited note as
        // an original legacy note; a still-pending published old value is OK.
        let loaded = self.load()?;
        if let Some(saved) = loaded.manifest["cardPlans"].get(&identity.item_id) {
            self.bound_plan(saved)?.at_target(live)?;
        } else if &live.display != target
            && !supported_prior(identity, previous, &live.note, &live.display)?
        {
            return Err(CONFLICT.into());
        }
        Ok(())
    }

    fn bound_plan(&self, value: &Value) -> Result<Plan, String> {
        let p = Plan::deserialize(value).map_err(|_| "Eagle INVALID_PLAN: managed display")?;
        if p.library_id != self.library_id {
            return Err("Eagle WRONG_LIBRARY: display plan".into());
        }
        let mut expected = parse_note(&p.expected.annotation, &p.library_id, &p.identity, None)?;
        let mut target = parse_note(&p.target.annotation, &p.library_id, &p.identity, None)?;
        let versions = target
            .as_object_mut()
            .and_then(|o| o.remove("versions"))
            .and_then(|v| v.as_array().cloned())
            .ok_or(CONFLICT)?;
        expected.as_object_mut().ok_or(CONFLICT)?.remove("versions");
        if expected != target
            || display(
                &target,
                &CardView {
                    title: p.target.title.clone(),
                    versions,
                },
            )? != p.target
        {
            return Err(CONFLICT.into());
        }
        Ok(p)
    }

    pub(in crate::resource_records::eagle) fn sync_card(
        &self,
        value: &Value,
    ) -> Result<(), String> {
        let p = self.bound_plan(value)?;
        let published = self.load()?;
        if published.manifest["cardPlans"].get(&p.identity.item_id) != Some(value) {
            return Err("Eagle DISPLAY_CONFLICT: not the current published card plan".into());
        }
        if p.at_target(&self.read_card(&p.identity)?)? {
            return Ok(());
        }
        let mut offer = value.clone();
        offer["revision"] = json!(published.revision);
        let result = self.transport.sync_card_display(&offer);
        // The official read API can lag the SDK. Poll only recognizable old
        // state, never a third state, and never resubmit the mutation.
        poll(|| {
            p.at_target(&self.read_card(&p.identity)?)
                .map(|done| done.then_some(()))
        })
        .map_err(|e| match result {
            Ok(()) => e,
            Err(why) => format!("{why}; {e}"),
        })
    }

    pub(in crate::resource_records::eagle) fn verify_card(
        &self,
        value: &Value,
    ) -> Result<(), String> {
        let p = self.bound_plan(value)?;
        let live = self.read_card(&p.identity)?;
        if p.bound_display(&live)? != &p.target {
            return Err("Eagle DISPLAY_UNVERIFIED: card not at published target".into());
        }
        Ok(())
    }
}

fn supported_prior(
    id: &CardIdentity,
    previous: Option<&CardView>,
    note: &Value,
    observed: &Display,
) -> Result<bool, String> {
    if note.get("versions").is_some() {
        Ok(previous.map(|p| display(note, p)).transpose()?.as_ref() == Some(observed))
    } else {
        Ok(id.known_initial_title(&observed.title, previous.is_some())
            || previous.is_some_and(|p| p.title == observed.title))
    }
}
