use super::{patch::Files, *};
use crate::resource_records::batch::ItemStatus;
use serde_json::json;

impl MarkdownWrite {
    pub(super) fn readback(&self, operation: &Operation, value: &Value) -> Observation {
        self.observe_bound(operation, value)
            .unwrap_or_else(|reason| unknown(reason, None))
    }

    fn observe_bound(&self, operation: &Operation, value: &Value) -> Result<Observation, String> {
        let edit = Edit::from_op(operation)?;
        let plan = checked_plan(&edit, value)?;
        let files = self.files(&plan.source_path)?;
        let card = storage::read_file(&files.card)?;
        let index = match storage::read_file(&files.index) {
            Ok(bytes) => bytes,
            Err(reason) => {
                return Ok(unknown(
                    reason,
                    Some(json!({
                        "libraryId": self.library_id, "action": "metadata-update", "id": edit.id,
                        "sourcePath": plan.source_path, "observedCardSha256": digest(&card),
                    })),
                ));
            }
        };
        let observed = Fingerprints::of(&card, &index);
        let evidence = json!({
            "libraryId": self.library_id, "action": "metadata-update", "id": edit.id,
            "sourcePath": plan.source_path, "observed": observed,
            "cardMatchesAfter": observed.card_sha256 == plan.after.card_sha256,
            "indexMatchesAfter": observed.index_sha256 == plan.after.index_sha256,
        });
        let outcome = if observed == plan.after {
            match self
                .verify_publication(&card, &edit, &plan)
                .and_then(|()| confirm_unchanged(&files, &observed))
            {
                Ok(()) => Outcome::Applied,
                Err(reason) => Outcome::Unknown(reason),
            }
        } else {
            mismatch(&plan, &observed)
        };
        Ok(outcome.with_evidence(evidence))
    }

    fn verify_publication(&self, card: &[u8], edit: &Edit<'_>, plan: &Plan) -> Result<(), String> {
        let raw = std::str::from_utf8(card).map_err(|e| e.to_string())?;
        let (record, _) = model::parse(raw)?;
        let index = storage::load_index(&self.root, &self.resources_dir)?;
        let entry = index
            .records
            .iter()
            .find(|e| e.record.id() == edit.id)
            .ok_or("resource not present in published index")?;
        if record.id() != edit.id
            || entry.source_path != plan.source_path
            || entry.source_revision != model::fingerprint(raw)
            || record.tags() != edit.set
        {
            return Err(UNVERIFIED.into());
        }
        confirm_same_record(&record, &entry.record)
    }
}

const UNVERIFIED: &str =
    "published index and authoritative Markdown card do not establish the planned edit";

fn confirm_same_record(card: &Record, index: &Record) -> Result<(), String> {
    if serde_json::to_value(card).map_err(|e| e.to_string())?
        != serde_json::to_value(index).map_err(|e| e.to_string())?
    {
        return Err(UNVERIFIED.into());
    }
    Ok(())
}

fn confirm_unchanged(files: &Files, observed: &Fingerprints) -> Result<(), String> {
    if files.fingerprints()? != *observed {
        return Err("Markdown card or index changed during readback".into());
    }
    Ok(())
}

enum Outcome {
    Applied,
    Unknown(String),
    Conflict,
}

impl Outcome {
    fn with_evidence(self, evidence: Value) -> Observation {
        let evidence = Some(evidence);
        match self {
            Self::Applied => Observation {
                status: ItemStatus::Applied,
                reason: None,
                evidence,
            },
            Self::Unknown(reason) => unknown(reason, evidence),
            Self::Conflict => Observation {
                status: ItemStatus::Conflict,
                reason: Some(
                    "current Markdown card or index differs from the planned states".into(),
                ),
                evidence,
            },
        }
    }
}

fn unknown(reason: String, evidence: Option<Value>) -> Observation {
    Observation {
        status: ItemStatus::Unknown,
        reason: Some(reason),
        evidence,
    }
}

fn mismatch(plan: &Plan, observed: &Fingerprints) -> Outcome {
    if *observed == plan.before {
        Outcome::Unknown(
            "planned prior state observed; no evidence proves absence of a write".into(),
        )
    } else if observed.card_sha256 == plan.after.card_sha256
        && observed.index_sha256 == plan.before.index_sha256
    {
        Outcome::Unknown("card is updated but index publication is not verified; inspect and rebuild explicitly if authorized".into())
    } else {
        Outcome::Conflict
    }
}
