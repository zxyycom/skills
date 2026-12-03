//! Check only versions affected by a local candidate, without rewriting legacy bodies.
use super::{Candidate, Step};
use crate::resource_records::{
    batch::Operation,
    eagle::write::local_index::{body_violation, versions},
    projection::ExactRef,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

impl Candidate {
    pub(super) fn check_body(&self, base: &Value, ops: &[Operation]) -> Result<(), String> {
        let before: BTreeMap<_, _> = versions(base).collect();
        let mut touched = BTreeSet::new();
        for (step, op) in self.steps.iter().zip(ops) {
            step.touch_versions(op, &mut touched)?;
            if !step.replayed
                && let Some(id) = relation_id(op)
            {
                touched.extend(
                    [base, &self.manifest]
                        .into_iter()
                        .flat_map(|doc| relation_endpoints(doc, id)),
                );
            }
        }
        for (reference, version) in versions(&self.manifest) {
            if (touched.contains(&reference) || before.get(&reference) != Some(&version))
                && let Some(violation) = body_violation(reference, version)
            {
                return Err(format!("Eagle BODY_LIMIT: {violation}"));
            }
        }
        Ok(())
    }
}

impl Step {
    fn touch_versions(&self, op: &Operation, touched: &mut BTreeSet<String>) -> Result<(), String> {
        if self.replayed {
            return Ok(());
        }
        touched.extend(self.focus.iter().cloned());
        match op {
            Operation::Successor { successor_of, .. } => {
                touched.insert(ExactRef::parse(successor_of)?.version_ref());
            }
            Operation::PackCreate { members, .. } => {
                for member in members {
                    touched.insert(ExactRef::parse(&member.target)?.version_ref());
                }
            }
            _ => {}
        }
        if self.summary["previousCurrent"] != self.summary["currentRef"] {
            touched.extend(self.summary["previousCurrent"].as_str().map(str::to_owned));
            touched.extend(self.summary["currentRef"].as_str().map(str::to_owned));
        }
        Ok(())
    }
}

fn relation_endpoints<'a>(manifest: &'a Value, id: &'a str) -> impl Iterator<Item = String> + 'a {
    crate::resource_records::eagle::projection::array(manifest, "relations")
        .iter()
        .filter(move |edge| edge["id"] == id)
        .flat_map(|edge| {
            edge["from"]
                .as_str()
                .into_iter()
                .chain(edge["to"].as_str().filter(|_| edge["terminal"] != true))
        })
        .filter_map(|reference| ExactRef::parse(reference).ok().map(|r| r.version_ref()))
}

fn relation_id(op: &Operation) -> Option<&str> {
    match op {
        Operation::RelationAdd { id, .. }
        | Operation::RelationRemove { id }
        | Operation::RelationUpdate { id, .. } => Some(id),
        _ => None,
    }
}
