use super::*;

#[derive(Clone, Copy, Default)]
pub(super) enum Proof {
    #[default]
    Exact,
    Missing,
    WrongHash,
    Offline,
    NewRevision,
}

#[derive(Default)]
pub(super) struct Probe {
    pub(super) loses_receipt: bool,
    pub(super) proof: Proof,
    pub(super) prepared: Vec<String>,
    pub(super) observed: Vec<String>,
    pub(super) committed: Vec<String>,
}

fn registration_ref(operation: &Operation) -> &str {
    let Operation::Register { reference, .. } = operation else {
        panic!("fixture needs register")
    };
    reference
}

impl WriteAdapter for Probe {
    fn library_id(&self) -> &str {
        "demo"
    }

    fn capability(&self, _: &Operation) -> Result<(), String> {
        Ok(())
    }

    fn prepare(&mut self, operation: &Operation, source: Option<&Source>) -> Result<Value, String> {
        let reference = registration_ref(operation);
        let source = source.unwrap();
        self.prepared.push(reference.into());
        Ok(
            json!({"registration": { "reference": reference, "source": source.path, "sha256": source.sha256 }}),
        )
    }

    fn commit(&mut self, operation: &Operation, _: &Value) -> Result<(), String> {
        self.committed.push(registration_ref(operation).into());
        if self.loses_receipt {
            Err("lost receipt".into())
        } else {
            Ok(())
        }
    }

    fn read_back(&mut self, operation: &Operation, plan: &Value) -> Observation {
        let reference = registration_ref(operation);
        self.observed.push(reference.into());
        if matches!(self.proof, Proof::Offline) {
            return Observation::reason(ItemStatus::Unknown, "Eagle readback unavailable");
        }
        Observation {
            status: ItemStatus::Applied,
            reason: None,
            evidence: self.evidence(reference, plan),
        }
    }
}

impl Probe {
    fn evidence(&self, reference: &str, plan: &Value) -> Option<Value> {
        if matches!(self.proof, Proof::Missing) {
            return None;
        }
        let revision = if matches!(self.proof, Proof::NewRevision) {
            OTHER_REVISION
        } else {
            REVISION
        };
        let sha256 = match self.proof {
            Proof::WrongHash => REVISION,
            _ => plan["registration"]["sha256"].as_str().unwrap(),
        };
        Some(json!({
            "libraryId": "demo", "revision": revision, "itemId": "snapshot-17",
            "object": { "itemId": "original-17", "ref": reference, "sha256": sha256 }
        }))
    }
}
