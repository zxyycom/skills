//! Stable public preview facts and durable, library-scoped request receipts.
use super::{super::*, display::Plans};
use std::collections::BTreeMap;

/// The public JSON is retained verbatim for old receipts and digest stability.
/// Business logic uses the separately validated, named fields.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::resource_records::eagle::write) struct Summary {
    pub(in crate::resource_records::eagle::write) output: Value,
    reference: Option<String>,
    cards: Vec<DisplayTitle>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct DisplayTitle {
    item_id: String,
    expected_title: Value,
    target_title: Value,
}

impl Summary {
    fn new(output: Value, reference: Option<String>, cards: Vec<DisplayTitle>) -> Self {
        Self {
            output,
            reference,
            cards,
        }
    }

    pub(in crate::resource_records::eagle::write) fn reference(&self) -> Option<&str> {
        self.reference.as_deref()
    }

    fn with_cards(&self, cards: &[DisplayTitle]) -> Result<Value, String> {
        let mut output = self.output.clone();
        output["cards"] = serde_json::to_value(cards).map_err(|e| e.to_string())?;
        Ok(output)
    }
}

pub(in crate::resource_records::eagle::write) fn request_hash(
    op: &Operation,
    source: Option<&str>,
) -> Result<String, String> {
    digest_value(&json!([op, source]))
}

fn row<'a>(m: &'a Value, text: &str) -> Option<&'a Value> {
    let r = ExactRef::parse(text).ok()?;
    super::find_version(m, r).ok().flatten()
}

fn members(v: &Value) -> Result<Vec<Value>, String> {
    let mut rows = Vec::new();
    for f in v.get("file").into_iter().chain(super::array(v, "members")) {
        rows.push(json!({"ref":super::public_file_ref(v,f)?,"originRef":f["originRef"],"sha256":f["sha256"],"filename":f["filename"]}));
    }
    rows.extend_from_slice(super::array(v, "pack"));
    Ok(rows)
}

pub(in crate::resource_records::eagle::write) fn summary(
    base: &Value,
    next: &Value,
    op: &Operation,
    focus: Option<&str>,
    cards: &Plans,
) -> Result<Summary, String> {
    if focus.is_none()
        && let Operation::MetadataUpdate { id, .. } = op
    {
        return Ok(record_summary(base, next, id));
    }
    let parent = match op {
        Operation::Successor { successor_of, .. } => Some(successor_of.as_str()),
        _ => focus,
    };
    let before = parent.and_then(|r| row(base, r));
    let after = focus.and_then(|r| row(next, r));
    let lineage = focus
        .and_then(|s| ExactRef::parse(s).ok())
        .and_then(|s| {
            resources(next)
                .ok()?
                .iter()
                .find(|r| r["id"] == s.resource)?["lineageId"]
                .as_str()
        })
        .unwrap_or_default();
    let displays = display_titles(cards);
    let output = json!({"ref":focus,"parent":after.map(|v|&v["parent"]),"before":before.map(|v|&v["snapshot"]),
        "snapshot":after.map(|v|&v["snapshot"]),"members":after.map(members).transpose()?,
        "previousCurrent":base["currentByLineage"][lineage],"currentRef":next["currentByLineage"][lineage],
        "isCurrent":focus.zip(after).and_then(|(r,v)|index::version_current(next["currentByLineage"].get(lineage), v, r)),"cards":displays});
    Ok(Summary::new(output, focus.map(str::to_owned), displays))
}

fn record_summary(base: &Value, next: &Value, id: &str) -> Summary {
    let fields = |m: &Value| {
        resources(m)
            .ok()?
            .iter()
            .find(|r| r["id"] == id)
            .map(super::successor::snapshot)
    };
    Summary::new(
        json!({"metadataScope":"record","recordId":id,"ref":null,"before":fields(base),"snapshot":fields(next),"cards":[]}),
        None,
        vec![],
    )
}

pub(in crate::resource_records::eagle::write) fn make_plan(
    eagle: &Eagle,
    op: &Operation,
    source: Option<&Source>,
    applying: bool,
) -> Result<Plan, PrepareError> {
    let planner = Planner::load(eagle, op, source, applying)?;
    let plan = match receipt(&planner.loaded.manifest, op, &planner.hash)? {
        Some(receipt) => planner.replay(receipt)?,
        None => planner.propose(applying)?,
    };
    Ok(plan)
}

struct Planner<'a> {
    eagle: &'a Eagle,
    op: &'a Operation,
    source: Option<&'a Source>,
    hash: String,
    loaded: Loaded,
}

impl<'a> Planner<'a> {
    fn load(
        eagle: &'a Eagle,
        op: &'a Operation,
        source: Option<&'a Source>,
        applying: bool,
    ) -> Result<Self, String> {
        eagle.capability(op)?;
        let loaded = eagle.load()?;
        if applying {
            eagle.preflight_publication(&loaded.revision)?;
        }
        eagle.project(&loaded)?;
        Ok(Self {
            eagle,
            op,
            source,
            hash: request_hash(op, source.map(|s| s.sha256.as_str()))?,
            loaded,
        })
    }

    fn replay(&self, receipt: &Value) -> Result<Plan, String> {
        Ok(Plan {
            library_id: self.eagle.library_id.clone(),
            revision: self.loaded.revision.clone(),
            after: digest_value(&self.loaded.manifest)?,
            unchanged: true,
            source_sha256: self.source.map(|s| s.sha256.clone()),
            registration: None,
            request_hash: self.hash.clone(),
            plan_digest: required(receipt, "planDigest")?.into(),
            replayed: true,
            summary: Summary::new(receipt["summary"].clone(), None, vec![]),
            // An unavailable display plan must not erase a proven business
            // receipt; commit/observation will retain the display uncertainty.
            cards: receipt_plans(&self.loaded.manifest, receipt).unwrap_or_default(),
        })
    }

    fn propose(&self, applying: bool) -> Result<Plan, PrepareError> {
        let target = super::Target::from_manifest(&self.loaded.manifest, self.op)?;
        let focus = target.focus.as_deref();
        let pending = super::intent::check(&target.base, self.op, &self.hash, focus)?;
        let source = self.source.map(|s| (s.path.as_path(), s.sha256.as_str()));
        let (draft, cards) = target.plan(self.eagle, &self.loaded, source, pending.is_some())?;
        check_candidate(
            &draft,
            &cards,
            applying && self.eagle.fixed_trial,
            pending.is_some(),
        )?;
        let summary = summary(&target.base, &draft.manifest, self.op, focus, &cards)?;
        let prior = super::intent::digest_prior(&target.base, &self.loaded.revision, pending)?;
        self.authorize(draft, cards, summary, prior)
            .map_err(Into::into)
    }

    fn authorize(
        &self,
        draft: Draft,
        cards: Plans,
        summary: Summary,
        prior: &str,
    ) -> Result<Plan, String> {
        let plan_digest =
            self.authorization_digest(&summary, &cards, draft.registration.as_ref(), prior)?;
        let plan = Plan {
            library_id: self.eagle.library_id.clone(),
            revision: self.loaded.revision.clone(),
            after: digest_value(&draft.manifest)?,
            unchanged: self.loaded.manifest == draft.manifest
                && cards
                    .iter()
                    .all(|(id, p)| self.loaded.manifest["cardPlans"][id] == *p),
            source_sha256: self.source.map(|s| s.sha256.clone()),
            registration: draft.registration,
            request_hash: self.hash.clone(),
            plan_digest,
            replayed: false,
            summary,
            cards,
        };
        check_capacity(draft.manifest, self.op, &plan)?;
        Ok(plan)
    }

    fn authorization_digest(
        &self,
        summary: &Summary,
        cards: &Plans,
        registration: Option<&Registration>,
        prior: &str,
    ) -> Result<String, String> {
        let mut authorized_cards = summary.cards.clone();
        let mut display_cas = serde_json::Map::new();
        for (id, p) in cards {
            display_cas.insert(id.clone(), json!(digest_value(p)?));
        }
        // Lost Add receipt: the registration key, original digest and target slot
        // pin the same operation even after an orphan's native ID becomes known.
        if let Some(reg) = registration.filter(|r| r.fresh) {
            let added = reg.reuse.as_deref().unwrap_or(PENDING_OBJECT);
            display_cas.shift_remove(added);
            authorized_cards.retain(|row| row.item_id != added);
        }
        digest_value(&json!([
            &self.eagle.library_id,
            prior,
            &self.hash,
            summary.with_cards(&authorized_cards)?,
            display_cas
        ]))
    }
}

fn check_candidate(
    draft: &Draft,
    cards: &Plans,
    applying_trial: bool,
    pending: bool,
) -> Result<(), PrepareError> {
    if applying_trial && !cards.is_empty() {
        return Err(PrepareError::Rejected(
            "Eagle UNSUPPORTED: the fixed-index trial does not enable media card updates".into(),
        ));
    }
    if pending
        && draft
            .registration
            .as_ref()
            .is_none_or(|reg| reg.reuse.is_none())
    {
        return Err(PrepareError::Unknown(
            "Eagle IMPORT_UNCONFIRMED: no verified object for the recorded Add; do not reimport"
                .into(),
        ));
    }
    Ok(())
}

fn check_capacity(mut candidate: Value, op: &Operation, plan: &Plan) -> Result<(), String> {
    install(&mut candidate, op, plan, &plan.cards)?;
    // Account for envelope fields and the size of a still-unknown import's
    // escaped CAS note (bounded to 256 KiB each by the card owner).
    let pending = plan.cards.contains_key(PENDING_OBJECT);
    let reserve = 4096 + if pending { 4 * 1024 * 1024 } else { 0 };
    if serde_json::to_vec(&candidate)
        .map_err(|e| e.to_string())?
        .len() as u64
        + reserve
        > index::MAX_INDEX
    {
        return Err(
            "Eagle INDEX_CAPACITY: planned fixed index exceeds safe publication size".into(),
        );
    }

    Ok(())
}

pub(in crate::resource_records::eagle::write) fn receipt<'a>(
    m: &'a Value,
    op: &Operation,
    hash: &str,
) -> Result<Option<&'a Value>, String> {
    let receipt = if let Some(id) = super::receipt_key(op) {
        let r = m["receipts"].get(id);
        if r.is_some_and(|r| r["requestHash"] != hash) {
            return Err(
                "Eagle REQUEST_CONFLICT: request ID used with different parameters or source"
                    .into(),
            );
        }
        r
    } else if matches!(
        op,
        Operation::MetadataUpdateRef { .. } | Operation::MetadataUpdate { .. }
    ) && m["corrections"].is_object()
    {
        super::operation_ref(m, op)?
            .and_then(|text| m["corrections"].get(text))
            .filter(|r| r["requestHash"] == hash)
    } else {
        None
    };
    if let Some(r) = receipt {
        validate_receipt(r)?;
    }
    Ok(receipt)
}

fn validate_receipt(r: &Value) -> Result<(), String> {
    if !valid_hash(required(r, "planDigest")?) || !r["summary"].is_object() {
        return Err("Eagle INVALID_INDEX: malformed publication receipt".into());
    }
    Ok(())
}

pub(in crate::resource_records::eagle::write) fn receipt_plans(
    m: &Value,
    receipt: &Value,
) -> Result<Plans, String> {
    receipt["cardIds"]
        .as_array()
        .ok_or("Eagle INVALID_INDEX: missing receipt cardIds")?
        .iter()
        .map(|id| {
            let id = id
                .as_str()
                .ok_or("Eagle INVALID_INDEX: invalid receipt card ID")?;
            Ok((id.to_owned(), super::display::stored(m, id)?.clone()))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()
}

pub(in crate::resource_records::eagle::write) fn install(
    m: &mut Value,
    op: &Operation,
    plan: &Plan,
    cards: &Plans,
) -> Result<(), String> {
    if m.get("cardPlans").is_some_and(|value| !value.is_object()) {
        return Err("Eagle INVALID_INDEX: display plans are not a mapping; preserve and reconcile them before writing".into());
    }
    for (id, value) in cards {
        m["cardPlans"][id] = value.clone();
    }
    super::intent::clear(m, op);
    let slot = if let Some(id) = super::receipt_key(op) {
        &mut m["receipts"][id]
    } else if matches!(
        op,
        Operation::MetadataUpdateRef { .. } | Operation::MetadataUpdate { .. }
    ) && let Some(text) = plan.summary.reference()
    {
        &mut m["corrections"][text]
    } else {
        return Ok(());
    };
    let summary = plan.summary.with_cards(&display_titles(cards))?;
    *slot = json!({"requestHash":plan.request_hash,"planDigest":plan.plan_digest,
        "summary":summary,"cardIds":cards.keys().collect::<Vec<_>>(),"cardPlanDigest":digest_value(cards)?});
    Ok(())
}

fn display_titles(cards: &Plans) -> Vec<DisplayTitle> {
    cards
        .iter()
        .map(|(id, p)| DisplayTitle {
            item_id: id.clone(),
            expected_title: p["expected"]["title"].clone(),
            target_title: p["target"]["title"].clone(),
        })
        .collect()
}
