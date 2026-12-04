//! One-way card projection from the single snapshot confirmed by the publisher.
use super::super::super::projection::required;
use super::{live::web_item, *};
use crate::resource_records::{eagle::http::CallError, projection::VersionMetadata};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

mod identity;

#[cfg(test)]
mod tests;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::resource_records) struct DisplayResult {
    pub item_id: String,
    #[serde(flatten)]
    pub outcome: DisplayOutcome,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub(in crate::resource_records) enum DisplayOutcome {
    Submitted {
        #[serde(rename = "nameTags")]
        name_tags: NameTags,
    },
    Unchanged {
        #[serde(rename = "nameTags")]
        name_tags: NameTags,
    },
    NotSubmitted {
        detail: String,
    },
    Rejected {
        detail: String,
    },
    Unknown {
        detail: String,
    },
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::resource_records) enum NameTags {
    Submitted,
    Unchanged,
    SkippedAmbiguous,
}

impl DisplayOutcome {
    fn not_submitted(detail: impl Into<String>) -> Self {
        Self::NotSubmitted {
            detail: detail.into(),
        }
    }
}

struct BoundVersion {
    current: bool,
    metadata: VersionMetadata,
}

#[derive(Default)]
struct BoundCard {
    versions: BTreeMap<String, Rc<BoundVersion>>,
    bindings: Vec<CardIdentity>,
    conflict: bool,
}

impl BoundCard {
    fn bind(&mut self, id: &str, file: &Value) {
        match identity::from_binding(id, file) {
            Ok(identity)
                if self.bindings.iter().all(|prior| {
                    prior.sha256 == identity.sha256
                        && (prior.filename.is_none()
                            || identity.filename.is_none()
                            || prior.filename == identity.filename)
                        && (prior.key != identity.key || prior.origin_ref == identity.origin_ref)
                }) =>
            {
                if !self.bindings.contains(&identity) {
                    self.bindings.push(identity);
                }
            }
            _ => self.conflict = true,
        }
    }

    fn patch(&self, technical: Vec<String>) -> CardPatch<'_> {
        let mut heads = self.versions.iter().filter(|(_, v)| v.current);
        let unique_head = heads.next().filter(|_| heads.next().is_none());
        let only = self
            .versions
            .first_key_value()
            .filter(|_| self.versions.len() == 1);
        let selected = only.or(unique_head);
        let annotation = match only {
            Some((_, version)) => version.metadata.body.clone(),
            None => self.combined_annotation(unique_head),
        };
        CardPatch {
            annotation,
            name: selected.map(|(_, v)| v.metadata.title.as_str()),
            tags: selected.map(|(_, v)| v.metadata.tags.iter().cloned().chain(technical).collect()),
        }
    }

    fn combined_annotation(&self, head: Option<(&String, &Rc<BoundVersion>)>) -> String {
        let mut annotation = String::new();
        let tail = self
            .versions
            .iter()
            .filter(|(r, _)| head.is_none_or(|(h, _)| r != &h));
        for ((reference, version), current) in head
            .into_iter()
            .map(|v| (v, true))
            .chain(tail.map(|v| (v, false)))
        {
            use std::fmt::Write as _;
            if !annotation.is_empty() {
                annotation.push_str("\n\n");
            }
            // The heading is one line even if a historical index title isn't.
            let title = version.metadata.title.replace(
                |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'),
                " ",
            );
            let label = if current { "，当前" } else { "" };
            let _ = writeln!(annotation, "----- {title}（{reference}{label}） -----");
            annotation.push_str(&version.metadata.body);
        }
        annotation
    }
}

#[derive(Serialize)]
struct CardPatch<'a> {
    annotation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tags: Option<Vec<String>>,
}

impl CardPatch<'_> {
    fn validate(&self, live: &Item) -> Result<(), String> {
        let invalid_name = self.name.is_some_and(|name| {
            name.trim().is_empty()
                || name.chars().any(char::is_control)
                || name.encode_utf16().count() > 255
        });
        let invalid_tags = self
            .tags
            .as_ref()
            .is_some_and(|tags| !identity::valid_target_tags(tags, live));
        if invalid_name || invalid_tags {
            return Err("Eagle DISPLAY_CAPACITY: invalid selected name or tags".into());
        }
        Ok(())
    }

    fn name_tags(&self, selected: NameTags) -> NameTags {
        if self.name.is_some() {
            selected
        } else {
            NameTags::SkippedAmbiguous
        }
    }

    fn matches(&self, item: &Item) -> bool {
        item.annotation.as_deref() == Some(&self.annotation)
            && self
                .name
                .is_none_or(|name| item.name.as_deref() == Some(name))
            && self.tags.as_ref().is_none_or(|tags| {
                let set = |tags: &[String]| tags.iter().cloned().collect::<BTreeSet<_>>();
                set(tags) == set(&item.tags)
            })
    }
}

fn cards(manifest: &Value) -> Result<BTreeMap<String, BoundCard>, String> {
    let mut cards = BTreeMap::<String, BoundCard>::new();
    let mut versions = HashSet::new();
    for record in resources(manifest)? {
        let id = required(record, "id")?;
        let lineage = record["lineageId"].as_str();
        for version in projection::array(record, "versions") {
            let head = lineage.and_then(|lineage| manifest["currentByLineage"].get(lineage));
            bind_version(&mut cards, &mut versions, id, version, head)?;
        }
    }
    Ok(cards)
}

fn bind_version(
    cards: &mut BTreeMap<String, BoundCard>,
    versions: &mut HashSet<String>,
    record_id: &str,
    version: &Value,
    head: Option<&Value>,
) -> Result<(), String> {
    let reference = format!("{record_id}@{}", required(version, "id")?);
    let r = ExactRef::parse(&reference)?;
    if r.member.is_some() || !versions.insert(reference.clone()) {
        return Err(format!(
            "Eagle INVALID_INDEX: duplicate or invalid version {reference}"
        ));
    }
    let mut row = None;
    for file in version
        .get("file")
        .into_iter()
        .chain(projection::array(version, "members"))
    {
        let item_id = required(file, "objectId")?;
        let card = cards.entry(item_id.into()).or_default();
        card.bind(item_id, file);
        if row.is_none() {
            let metadata = serde_json::from_value(version["snapshot"].clone())
                .map_err(|_| format!("Eagle INVALID_INDEX: invalid metadata for {reference}"))?;
            row = Some(Rc::new(BoundVersion {
                current: head.is_some_and(|head| head == &reference),
                metadata,
            }));
        }
        card.versions.insert(
            reference.clone(),
            Rc::clone(row.as_ref().expect("bound above")),
        );
    }
    Ok(())
}

impl Eagle {
    /// Call only with the validated, confirmed manifest while holding this
    /// target's publication qualification. Never loads, saves or hashes an
    /// index or original. `Err` is snapshot-wide; item failures are independent.
    pub(in crate::resource_records) fn sync_published_display(
        &self,
        manifest: &Value,
        fixed_item_id: &str,
    ) -> Result<Vec<DisplayResult>, String> {
        if manifest["libraryId"] != self.library_id {
            return Err("Eagle WRONG_LIBRARY: published display snapshot".into());
        }
        if !valid_item_id(fixed_item_id)
            || self
                .fixed_index_id
                .as_deref()
                .is_some_and(|id| id != fixed_item_id)
        {
            return Err("Eagle INVALID_ARGUMENT: invalid fixed ID for published display".into());
        }
        Ok(cards(manifest)?
            .into_iter()
            .map(|(item_id, card)| {
                let outcome = if item_id == fixed_item_id {
                    DisplayOutcome::not_submitted(
                        "Eagle DISPLAY_CONFLICT: fixed index is not a media card",
                    )
                } else {
                    self.update_published_card(manifest, &item_id, &card)
                };
                DisplayResult { item_id, outcome }
            })
            .collect())
    }

    fn update_published_card(
        &self,
        manifest: &Value,
        id: &str,
        card: &BoundCard,
    ) -> DisplayOutcome {
        let (live, patch) = match self.prepare_published_card(manifest, id, card) {
            Ok(update) => update,
            Err(detail) => return DisplayOutcome::not_submitted(detail),
        };
        if patch.matches(&live) {
            return DisplayOutcome::Unchanged {
                name_tags: patch.name_tags(NameTags::Unchanged),
            };
        }
        let mut payload = json!(patch);
        payload["id"] = json!(id);
        // The reply acknowledges submission. Independent verification is a separate operation.
        match self.transport.call(Tool::WebUpdate, payload) {
            Ok(_) => DisplayOutcome::Submitted {
                name_tags: patch.name_tags(NameTags::Submitted),
            },
            Err(CallError::NotSent(detail)) => {
                DisplayOutcome::not_submitted(format!("Eagle WRITE_NOT_APPLIED: {detail}"))
            }
            Err(CallError::Rejected(detail)) => DisplayOutcome::Rejected {
                detail: format!("Eagle WRITE_REJECTED: {detail}"),
            },
            Err(CallError::Unconfirmed(detail)) => DisplayOutcome::Unknown {
                detail: format!("Eagle WRITE_OUTCOME_UNKNOWN: {detail}"),
            },
        }
    }

    fn prepare_published_card<'a>(
        &self,
        manifest: &Value,
        id: &str,
        card: &'a BoundCard,
    ) -> Result<(Item, CardPatch<'a>), String> {
        if card.conflict || card.bindings.is_empty() {
            return Err("Eagle DISPLAY_CONFLICT: ambiguous or invalid direct binding".into());
        }
        let live = self.read_published_card(id)?;
        let technical = identity::technical_tags(&live)?;
        let compatible = card
            .bindings
            .iter()
            .filter(|binding| identity::matches_marker(&technical, binding))
            .collect::<Vec<_>>();
        if compatible.is_empty() {
            return Err(
                "Eagle DISPLAY_CONFLICT: registration marker does not match the direct binding"
                    .into(),
            );
        }
        let patch = card.patch(technical);
        if live.annotation.as_deref() != Some(&patch.annotation) {
            identity::check_handoff(manifest, &live, &compatible)?;
        }
        patch.validate(&live)?;
        // Recheck after identity/patch work, as close to the write as the
        // native API allows. The separate calls are not an atomic CAS.
        self.check_web_library()?;
        Ok((live, patch))
    }

    fn read_published_card(&self, id: &str) -> Result<Item, String> {
        self.check_web_library()?;
        let data = self.transport.call(Tool::WebCard, json!({"id":id}))?;
        let item = web_item(data, id, true)?;
        if item.is_deleted == Some(true) {
            return Err("Eagle ITEM_NOT_FOUND: deleted display item".into());
        }
        Ok(item)
    }
}
