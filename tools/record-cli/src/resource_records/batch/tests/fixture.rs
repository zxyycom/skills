use super::*;
use std::cell::RefCell;

pub(super) struct Fixture {
    pub(super) _dir: tempfile::TempDir,
    pub(super) target: Target,
    pub(super) request_file: PathBuf,
}

impl Fixture {
    pub(super) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let target = Target {
            library_id: "demo".into(),
            library_path: dir.path().join("library"),
        };
        fs::create_dir(&target.library_path).unwrap();
        let request_file = dir.path().join("request.yaml");
        Self {
            _dir: dir,
            target,
            request_file,
        }
    }

    pub(super) fn apply<A: WriteAdapter>(&self, request: &str, adapter: &mut A) -> Report {
        apply(
            &Request::parse(request).unwrap(),
            &self.request_file,
            &self.target,
            adapter,
        )
        .unwrap()
    }
}

#[derive(Default)]
pub(super) struct Adapter {
    pub(super) capabilities: RefCell<Vec<String>>,
    pub(super) prepared: Vec<String>,
    pub(super) committed: Vec<String>,
    pub(super) observed: Vec<String>,
    pub(super) reject: Option<&'static str>,
    pub(super) fail_prepare: Option<&'static str>,
    pub(super) unknown_prepare: bool,
    pub(super) lose_receipt: Option<&'static str>,
    pub(super) fail_readback: Option<&'static str>,
    pub(super) observed_partial_object: Option<&'static str>,
    pub(super) swap_source: Option<PathBuf>,
    pub(super) staged_source: Option<Source>,
    pub(super) staged_bytes: Vec<u8>,
}

fn id(op: &Operation) -> &str {
    match op {
        Operation::RelationRemove { id } => id,
        Operation::Register { reference, .. } => reference,
        _ => panic!("unexpected operation in fixture"),
    }
}

impl WriteAdapter for Adapter {
    type Plan = Value;
    fn library_id(&self) -> &str {
        "demo"
    }
    fn capability(&self, operation: &Operation) -> Result<(), String> {
        self.capabilities.borrow_mut().push(id(operation).into());
        if self.reject == Some(id(operation)) {
            Err("unsupported".into())
        } else {
            Ok(())
        }
    }
    fn prepare(
        &mut self,
        operation: &Operation,
        source: Option<&Source>,
    ) -> Result<Value, PrepareError> {
        let id = id(operation);
        self.prepared.push(id.into());
        if let Some(source) = source {
            self.staged_source = Some(source.clone());
        }
        if let Some(path) = self.swap_source.take() {
            fs::rename(&path, path.with_extension("parked")).unwrap();
            fs::write(path, b"replacement after staging").unwrap();
        }
        if self.fail_prepare == Some(id) {
            if self.unknown_prepare {
                Err(PrepareError::Unknown("precondition mismatch".into()))
            } else {
                Err(PrepareError::Rejected("precondition mismatch".into()))
            }
        } else {
            Ok(json!({ "id": id }))
        }
    }
    fn commit(&mut self, operation: &Operation, plan: &Value) -> Result<(), CommitError> {
        let id = id(operation);
        assert_eq!(plan["id"], id);
        self.committed.push(id.into());
        if let Some(source) = &self.staged_source {
            self.staged_bytes = fs::read(&source.path).unwrap();
        }
        if self.lose_receipt == Some(id) {
            Err("lost commit receipt".into())
        } else {
            Ok(())
        }
    }
    fn read_back(&mut self, operation: &Operation, plan: &Value) -> Observation {
        let id = id(operation);
        assert_eq!(plan["id"], id);
        self.observed.push(id.into());
        if self.fail_readback == Some(id) {
            Observation {
                status: ItemStatus::Unknown,
                reason: Some(
                    if self.observed_partial_object.is_some() {
                        "object seen; index unavailable"
                    } else {
                        "readback unavailable"
                    }
                    .into(),
                ),
                evidence: self
                    .observed_partial_object
                    .map(|id| json!({"unpublishedObjectIds": [id]})),
            }
        } else {
            Observation {
                status: ItemStatus::Applied,
                reason: None,
                evidence: Some(json!({"id": id})),
            }
        }
    }
}
