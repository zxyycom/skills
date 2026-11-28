mod probe;

use super::*;
use journal::confirmation::Confirmation;
use probe::{Probe, Proof};
use std::io::Write;

const ALL: &str = "library_id: demo
operations:
  - {action: register, ref: A@v1, source: original.bin}
  - {action: register, ref: B@v1, source: original.bin}
  - {action: register, ref: C@v1, source: original.bin}
  - {action: register, ref: D@v1, source: original.bin}
";
const SUFFIX: &str = "library_id: demo
operations:
  - {action: register, ref: B@v1, source: original.bin}
  - {action: register, ref: C@v1, source: original.bin}
  - {action: register, ref: D@v1, source: original.bin}
";
const FIRST: &str = "library_id: demo
operations:
  - {action: register, ref: A@v1, source: renamed.bin}
";
const REVISION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER_REVISION: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

struct Harness {
    fixture: Fixture,
    journal: PathBuf,
    prefix: Vec<u8>,
}

impl Harness {
    fn new() -> Self {
        let mut fixture = Fixture::new();
        fixture.target.adapter = "eagle".into();
        fs::write(
            fixture.request_file.with_file_name("original.bin"),
            b"synthetic",
        )
        .unwrap();
        let mut writer = Probe {
            loses_receipt: true,
            ..Probe::default()
        };
        let result = fixture.apply(ALL, &mut writer);
        assert_eq!(writer.committed, ["A@v1"]);
        assert_eq!(
            statuses(&result),
            [
                ItemStatus::Unknown,
                ItemStatus::NotExecuted,
                ItemStatus::NotExecuted,
                ItemStatus::NotExecuted
            ]
        );
        let journal = result.journal.unwrap();
        let prefix = fs::read(&journal).unwrap();
        Self {
            fixture,
            journal,
            prefix,
        }
    }

    fn preview(&self, probe: &mut Probe) -> Value {
        to_value(inspect_confirmation(&self.fixture.target, &self.journal, 1, probe).unwrap())
            .unwrap()
    }

    fn confirm(&self, value: &str, probe: &mut Probe) -> Result<Confirmation, String> {
        confirm_current_state(
            &self.fixture.target,
            &self.journal,
            1,
            ConfirmationAuthorization {
                value,
                operator: "fixture-operator",
                reason: "cold read matched exact index and original",
            },
            probe,
        )
    }

    fn verify_event(&self, preview: &Value) -> Vec<u8> {
        let bytes = fs::read(&self.journal).unwrap();
        let tail = bytes
            .strip_prefix(self.prefix.as_slice())
            .expect("original bytes must remain");
        assert_eq!(tail.iter().filter(|&&b| b == b'\n').count(), 1);
        let event: Value = serde_json::from_slice(tail).unwrap();
        assert_eq!(event["kind"], "confirmed-current-state");
        assert_eq!(event["index"], 1);
        let audit = &event["confirmation"];
        assert_eq!(audit["journalSha256"], preview["journalSha256"]);
        assert_eq!(audit["currentEvidence"], preview["currentEvidence"]);
        assert_eq!(audit["operator"], "fixture-operator");
        assert_eq!(
            audit["reason"],
            "cold read matched exact index and original"
        );
        assert!(audit["confirmedAtUnixSeconds"].as_u64().unwrap() > 0);
        bytes
    }
}

#[test]
fn confirmed_current_state_preserves_history_and_only_allows_suffix() {
    let h = Harness::new();
    let mut probe = Probe::default();
    let preview = h.preview(&mut probe);
    assert_eq!(preview["mode"], "preview");
    assert_eq!(preview["confirmable"], true);
    assert_eq!(preview["receiptRecorded"], false);
    assert_eq!(preview["historicalStatus"], "unknown");
    assert_eq!(preview["currentEvidence"]["object"]["ref"], "A@v1");
    assert_eq!(
        preview["observedAtStop"]["reason"],
        "commit receipt unavailable; stopped for reconciliation: lost receipt"
    );
    assert_eq!(preview["notExecutedOperations"], json!([2, 3, 4]));
    assert_eq!(fs::read(&h.journal).unwrap(), h.prefix);
    let token = preview["confirmationValue"].as_str().unwrap();
    let confirmed = to_value(h.confirm(token, &mut probe).unwrap()).unwrap();
    assert_eq!(confirmed["mode"], "confirmed");
    assert_eq!(confirmed["confirmed"], true);
    let confirmed_bytes = h.verify_event(&preview);
    assert!(h.confirm(token, &mut probe).is_err());
    assert!(!h.fixture.apply(ALL, &mut probe).is_applied());
    assert!(!h.fixture.apply(FIRST, &mut probe).is_applied());
    assert!(probe.committed.is_empty() && probe.prepared.is_empty());
    assert_eq!(probe.observed, ["A@v1", "A@v1"]);
    assert!(h.fixture.apply(SUFFIX, &mut probe).is_applied());
    assert_eq!(probe.committed, ["B@v1", "C@v1", "D@v1"]);
    assert_eq!(fs::read(&h.journal).unwrap(), confirmed_bytes);
}

#[test]
fn confirmation_refuses_incomplete_evidence_stale_binding_and_other_locks() {
    let h = Harness::new();
    let mut probe = Probe::default();
    let preview = h.preview(&mut probe);
    let token = preview["confirmationValue"].as_str().unwrap();
    assert!(h.confirm("wrong token", &mut probe).is_err());
    assert_rejected_evidence(&h, token, &mut probe);

    let recovery = journal::Recovery::bind(&h.fixture.target).unwrap();
    let lock = recovery.lock().unwrap().unwrap();
    assert!(inspect_confirmation(&h.fixture.target, &h.journal, 1, &mut probe).is_err());
    assert!(h.confirm(token, &mut probe).is_err());
    lock.release().unwrap();
    assert!(inspect_confirmation(&h.fixture.target, &h.journal, 2, &mut probe).is_err());

    let other = h.fixture.request_file.with_file_name("copy-recovery");
    fs::create_dir(&other).unwrap();
    let copy = other.join(h.journal.file_name().unwrap());
    fs::copy(&h.journal, &copy).unwrap();
    let target = Target {
        library_id: "demo".into(),
        library_path: h.fixture.target.library_path.clone(),
        recovery_dir: other,
        adapter: "eagle".into(),
    };
    assert!(inspect_confirmation(&target, &copy, 1, &mut probe).is_err());
    assert_eq!(fs::read(&h.journal).unwrap(), h.prefix);
    assert!(probe.committed.is_empty() && probe.prepared.is_empty());
}

fn assert_rejected_evidence(h: &Harness, token: &str, probe: &mut Probe) {
    for mode in [
        Proof::Missing,
        Proof::WrongHash,
        Proof::Offline,
        Proof::NewRevision,
    ] {
        probe.proof = mode;
        assert!(h.confirm(token, probe).is_err());
    }
    probe.proof = Proof::Exact;
}

#[test]
fn confirmation_rejects_damaged_or_nonterminal_journals() {
    for more in [
        b"{\"truncated\"".as_slice(),
        b"{\"kind\":\"pending\",\"index\":2,\"plan\":{}}\n",
    ] {
        let h = Harness::new();
        let mut probe = Probe::default();
        let preview = h.preview(&mut probe);
        let token = preview["confirmationValue"].as_str().unwrap();
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(&h.journal)
            .unwrap();
        file.write_all(more).unwrap();
        drop(file);
        assert!(inspect_confirmation(&h.fixture.target, &h.journal, 1, &mut probe).is_err());
        assert!(h.confirm(token, &mut probe).is_err());
        assert_eq!(
            fs::read(&h.journal).unwrap(),
            [h.prefix.as_slice(), more].concat()
        );
        assert_eq!(probe.observed, ["A@v1"]);
        assert!(!h.fixture.apply(SUFFIX, &mut probe).is_applied());
        assert!(probe.committed.is_empty() && probe.prepared.is_empty());
    }
    assert_changed_finalized_prefix_stays_blocked();
}

fn assert_changed_finalized_prefix_stays_blocked() {
    let h = Harness::new();
    let mut probe = Probe::default();
    let preview = h.preview(&mut probe);
    h.confirm(preview["confirmationValue"].as_str().unwrap(), &mut probe)
        .unwrap();
    let confirmed = String::from_utf8(fs::read(&h.journal).unwrap()).unwrap();
    let tampered = confirmed.replacen("lost receipt", "altered historical text", 1);
    assert_ne!(tampered, confirmed);
    fs::write(&h.journal, tampered).unwrap();
    assert!(!h.fixture.apply(SUFFIX, &mut probe).is_applied());
    assert!(probe.committed.is_empty() && probe.prepared.is_empty());
}

#[test]
fn confirmation_reads_original_v1_pending_with_origin_in_place() {
    let h = Harness::new();
    let legacy = original_v1_stream(&h.prefix, true);
    fs::write(&h.journal, &legacy).unwrap();
    fs::remove_file(h.fixture.request_file.with_file_name("original.bin")).unwrap();
    let mut probe = Probe::default();
    let preview = h.preview(&mut probe);
    assert_eq!(preview["confirmable"], true);
    assert_eq!(preview["historicalStatus"], "unknown");
    assert!(preview.get("observedAtStop").is_none());
    let (copied_target, copied_journal) = copied_v1(&h);
    assert!(inspect_confirmation(&copied_target, &copied_journal, 1, &mut probe).is_err());
    h.confirm(preview["confirmationValue"].as_str().unwrap(), &mut probe)
        .unwrap();
    assert!(fs::read(h.journal).unwrap().starts_with(&legacy));
    assert!(probe.committed.is_empty() && probe.prepared.is_empty());
}

#[test]
fn legacy_v1_without_directory_binding_never_yields_confirmation() {
    let h = Harness::new();
    let legacy = original_v1_stream(&h.prefix, false);
    fs::write(&h.journal, &legacy).unwrap();
    let (copied_target, copied_journal) = copied_v1(&h);
    let mut probe = Probe::default();
    for (target, path) in [
        (&h.fixture.target, &h.journal),
        (&copied_target, &copied_journal),
    ] {
        let preview = to_value(inspect_confirmation(target, path, 1, &mut probe).unwrap()).unwrap();
        assert_eq!(preview["confirmable"], false);
        assert_eq!(preview["historicalStatus"], "unknown");
        assert!(
            preview["reason"]
                .as_str()
                .unwrap()
                .contains("trusted recovery directory")
        );
        assert!(preview.get("confirmationValue").is_none());
        assert!(preview.get("currentEvidence").is_none());
        let authorization = ConfirmationAuthorization {
            value: REVISION,
            operator: "fixture",
            reason: "matches",
        };
        let error = confirm_current_state(target, path, 1, authorization, &mut probe)
            .err()
            .unwrap();
        assert!(error.contains("trusted recovery directory"));
        assert_eq!(fs::read(path).unwrap(), legacy);
    }
    assert!(probe.observed.is_empty() && probe.committed.is_empty() && probe.prepared.is_empty());
}

fn copied_v1(h: &Harness) -> (Target, PathBuf) {
    let directory = h.fixture.request_file.with_file_name("legacy-copy");
    fs::create_dir(&directory).unwrap();
    let copy = directory.join(h.journal.file_name().unwrap());
    fs::copy(&h.journal, &copy).unwrap();
    let target = Target {
        library_id: h.fixture.target.library_id.clone(),
        library_path: h.fixture.target.library_path.clone(),
        recovery_dir: directory,
        adapter: h.fixture.target.adapter.clone(),
    };
    (target, copy)
}

fn original_v1_stream(prefix: &[u8], keep_origin: bool) -> Vec<u8> {
    let mut lines = prefix.split(|&b| b == b'\n');
    let mut header: Value = serde_json::from_slice(lines.next().unwrap()).unwrap();
    header.as_object_mut().unwrap().remove("recovery_dir");
    let mut pending: Value = serde_json::from_slice(lines.next().unwrap()).unwrap();
    if !keep_origin {
        pending.as_object_mut().unwrap().remove("origin");
        // This writer predates persistent evidence of the recovery directory.
        pending["plan"]["registration"]["source"] = json!("D:\\no-longer-present\\original.bin");
    }
    format!("{header}\n{pending}\n").into_bytes()
}
