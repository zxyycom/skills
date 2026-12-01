//! Derive one display per *directly* bound card, never from frozen pack aliases.
use super::super::{
    object::{CardIdentity, CardView},
    *,
};
mod name;
pub(in crate::resource_records::eagle) use name::name_target;
use std::collections::BTreeMap;
pub(in crate::resource_records::eagle::write) type Plans = BTreeMap<String, Value>;

struct Card {
    identity: CardIdentity,
    view: CardView,
}

fn views(m: &Value) -> Result<BTreeMap<String, Card>, String> {
    let mut result = BTreeMap::<String, Card>::new();
    for r in resources(m)? {
        let lineage = r["lineageId"].as_str().unwrap_or_default();
        for v in super::array(r, "versions") {
            let reference = format!("{}@{}", required(r, "id")?, required(v, "id")?);
            let active = index::version_current(m["currentByLineage"].get(lineage), v, &reference);
            let title = required(&v["snapshot"], "title")?;
            for f in v.get("file").into_iter().chain(super::array(v, "members")) {
                bind_view(&mut result, v, f, title, active)?;
            }
        }
    }
    // With no active version on this card keep the last authorized default
    // if still bound, rather than overwriting it with the oldest title.
    for (id, card) in &mut result {
        card.retain_bound_title(&m["cardPlans"][id]);
    }
    Ok(result)
}

fn card_identity(f: &Value, id: &str) -> Result<CardIdentity, String> {
    Ok(CardIdentity {
        item_id: id.into(),
        origin_ref: canonical_ref(required(f, "originRef")?)?,
        key: required(f, "registrationKey")?.into(),
        sha256: required(f, "sha256")?.into(),
        filename: f["filename"].as_str().map(str::to_owned),
    })
}

fn bind_view(
    result: &mut BTreeMap<String, Card>,
    v: &Value,
    f: &Value,
    title: &str,
    active: Option<bool>,
) -> Result<(), String> {
    let id = required(f, "objectId")?;
    let endpoint = super::public_file_ref(v, f)?;
    let identity = card_identity(f, id)?;
    if result.get(id).is_some_and(|c| !c.matches(&identity)) {
        return Err(format!(
            "Eagle OBJECT_CONFLICT: multiple registration identities for display card {id}"
        ));
    }
    let card = result.entry(id.to_owned()).or_insert_with(|| Card {
        identity,
        view: CardView {
            title: title.into(),
            versions: vec![],
        },
    });
    if active == Some(true) {
        card.view.title = title.into();
    }
    let mut row = json!({"ref":endpoint,"snapshot":v["snapshot"],"current":active});
    if let Some(basis) = v.get("snapshotBasis") {
        row["snapshotBasis"] = basis.clone();
    }
    card.view.versions.push(row);

    Ok(())
}

impl Card {
    fn matches(&self, identity: &CardIdentity) -> bool {
        self.identity.key == identity.key
            && self.identity.origin_ref == identity.origin_ref
            && self.identity.sha256 == identity.sha256
            && self.identity.filename == identity.filename
    }

    fn retain_bound_title(&mut self, prior: &Value) {
        let prior = prior["target"]["title"].as_str();
        if !self.view.versions.iter().any(|row| row["current"] == true)
            && let Some(title) = prior.filter(|title| {
                self.view
                    .versions
                    .iter()
                    .any(|row| row["snapshot"]["title"] == *title)
            })
        {
            self.view.title = title.to_owned();
        }
    }

    fn affected(&self, focus: Option<&str>, old: Option<&CardView>) -> bool {
        let matches_focus = focus.is_some_and(|r| {
            self.view.versions.iter().any(|row| {
                row["ref"]
                    .as_str()
                    .and_then(|s| ExactRef::parse(s).ok())
                    .is_some_and(|f| f.version_ref() == r)
            })
        });
        matches_focus
            || old.is_none_or(|v| v.versions != self.view.versions || v.title != self.view.title)
    }
}

pub(in crate::resource_records::eagle::write) fn plan(
    eagle: &Eagle,
    before: &Value,
    after: &Value,
    focus: Option<&str>,
) -> Result<Plans, String> {
    if before
        .get("cardPlans")
        .is_some_and(|plans| !plans.is_object())
    {
        return Err("Eagle DISPLAY_CONFLICT: malformed historical display plans".into());
    }
    let previous = views(before)?;
    let mut plans = Plans::new();
    for (id, card) in views(after)? {
        let old = previous.get(&id).map(|c| &c.view);
        if !card.affected(focus, old) {
            continue;
        }
        if id == PENDING_OBJECT {
            eagle.check_card_capacity(&card.identity, &card.view)?;
            plans.insert(id, Value::Null);
        } else {
            let plan = eagle.preflight_card(&card.identity, old, &card.view)?;
            let plan = reconcile_cas(&before["cardPlans"][&id], plan)?;
            plans.insert(id, plan);
        }
    }
    Ok(plans)
}

pub(in crate::resource_records::eagle::write) fn sync<'a>(
    eagle: &Eagle,
    m: &Value,
    ids: impl Iterator<Item = &'a String>,
    revision: &str,
) -> Result<(), String> {
    for id in ids {
        let plan = stored(m, id)?;
        eagle.sync_card(plan, revision)?;
    }
    eagle.require_current(revision)
}

pub(in crate::resource_records::eagle::write) fn stored<'a>(
    m: &'a Value,
    id: &str,
) -> Result<&'a Value, String> {
    m["cardPlans"]
        .get(id)
        .filter(|plan| plan.is_object())
        .ok_or_else(|| format!("Eagle INVALID_INDEX: missing display plan for {id}"))
}

fn reconcile_cas(stored: &Value, plan: Value) -> Result<Value, String> {
    // A no-op still authorizes only the two previously published CAS states.
    if stored.is_null() || stored["target"] != plan["target"] {
        return Ok(plan);
    }
    if plan["expected"] != stored["expected"] && plan["expected"] != stored["target"] {
        return Err("Eagle DISPLAY_CONFLICT: card differs from both published CAS states".into());
    }
    Ok(stored.clone())
}
