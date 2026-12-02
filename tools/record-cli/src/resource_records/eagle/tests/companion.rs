//! Real mailbox exchange and Node companion, with no running Eagle or network.

mod display;
mod guards;
mod lifecycle;

use super::{super::service::Companion, *};
use std::process::{Child, Command};

const REGISTER_ONLY: &str = "library_id: fixture\noperations:\n  - {action: register, ref: R@v1, source: unique-file-name.png, title: Original, tags: [original]}\n";
const ADD_EVIDENCE: &str =
    "  - {action: relation-add, id: e, from: R@v1, to: evidence, type: evidence, terminal: true}\n";

struct Mailbox {
    f: Fixture,
    index: PathBuf,
    dir: PathBuf,
    config: PathBuf,
}

impl Mailbox {
    fn new() -> Self {
        let f = Fixture::new();
        let index = f
            .fixed(&json!({"schemaVersion":2,"libraryId":"fixture","idHighWater":0,"currentByLineage":{},"receipts":{},"cardPlans":{},"resources":[],"relations":[]}));
        let dir = f.tmp.path().join("mailbox");
        fs::create_dir(&dir).unwrap();
        let config = f.tmp.path().join("approved.json");
        fs::write(&config, json!({"library":f.probe.borrow().path,"libraryId":"fixture","itemId":"FIXED","mailbox":dir}).to_string()).unwrap();
        f.source();
        Self {
            f,
            index,
            dir,
            config,
        }
    }

    fn host(&self) -> Host {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/eagle-fixed-index-service.cjs");
        let child = Command::new("node")
            .arg(script)
            .arg(&self.config)
            .arg(&self.index)
            .spawn()
            .expect("Node is required for the offline Eagle companion fixture");
        let host = Host(child);
        wait_file(&self.f.tmp.path().join("host-ready"));
        host
    }

    fn calls(&self) -> String {
        match fs::read_to_string(self.f.tmp.path().join("sdk-calls")) {
            Ok(calls) => calls,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => panic!("cannot verify SDK calls: {e}"),
        }
    }

    fn writer(&self) -> Eagle {
        let mut eagle = self.f.reopen_fixed();
        Companion::fixture(
            &mut eagle,
            self.dir.clone(),
            "FIXED",
            Duration::from_secs(15),
        );
        eagle
    }

    fn apply_register(&self, following_operations: &str, mut adapter: Eagle) -> Value {
        let target = Target {
            library_id: "fixture".into(),
            library_path: self.f.probe.borrow().path.clone(),
        };
        let report = batch::apply(
            &Request::parse(&format!("{REGISTER_ONLY}{following_operations}")).unwrap(),
            &self.f.tmp.path().join("request.yaml"),
            &target,
            &mut adapter,
        )
        .unwrap();
        serde_json::to_value(report).unwrap()
    }
}

struct Host(Child);

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn plugin_fixture(file: &str, name: &str) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(file);
    let result = Command::new("node")
        .args(["--test", "--test-reporter=tap", "--test-name-pattern", name])
        .arg(fixture)
        .output()
        .expect("Node is required for the offline Eagle plugin lifecycle fixtures");
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(
        result.status.success() && stdout.lines().any(|line| line == format!("ok 1 - {name}")),
        "{stdout}\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn wait_file(path: &Path) {
    let until = Instant::now() + Duration::from_secs(4);
    while !path.is_file() {
        assert!(Instant::now() < until, "did not receive {path:?}");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn ordinary_batch_publishes_through_the_event_driven_companion_and_reads_back() {
    let fixture = Mailbox::new();
    let _host = fixture.host();
    let before = sha(&fs::read(&fixture.index).unwrap());
    let report = fixture.apply_register(ADD_EVIDENCE, fixture.writer());
    assert_eq!(report["status"], "applied", "{report}");
    let read = fixture.f.reopen_fixed().current().unwrap();
    assert_eq!(read.record("R").unwrap().tags, ["original"]);
    assert_eq!(read.edges.len(), 1);
    assert_eq!(read.edges[0].from, "R@v1");
    assert_eq!(read.revision, sha(&fs::read(&fixture.index).unwrap()));
    assert_ne!(read.revision, before);
    assert_eq!(report["operations"][1]["evidence"]["itemId"], "FIXED");
    assert_eq!(fixture.calls(), "FIXED\nFIXED\n");
    let offers = fs::read_to_string(fixture.f.tmp.path().join("offers")).unwrap();
    assert_eq!(
        offers.lines().count(),
        2,
        "one published request per operation"
    );
    assert_eq!(fixture.f.probe.borrow().adds, 1);
}

#[test]
fn missing_companion_leaves_a_reusable_import_and_stops_the_batch() {
    let fixture = Mailbox::new();
    let before = fs::read(&fixture.index).unwrap();
    let mut writer = fixture.f.reopen_fixed();
    Companion::fixture(
        &mut writer,
        fixture.dir.clone(),
        "FIXED",
        Duration::from_millis(250),
    );
    let report = fixture.apply_register(ADD_EVIDENCE, writer);
    assert_eq!(report["operations"][0]["status"], "unknown", "{report}");
    assert_eq!(
        report["operations"][0]["evidence"]["unpublishedObjectIds"],
        json!(["CREATED-1"])
    );
    assert_eq!(report["operations"][1]["status"], "not-executed");
    assert_eq!(fixture.f.probe.borrow().adds, 1);
    assert!(fixture.calls().is_empty());
    assert_eq!(fs::read(&fixture.index).unwrap(), before);
    assert_eq!(fs::read_dir(&fixture.dir).unwrap().count(), 0);

    let _host = fixture.host();
    let report = fixture.apply_register("", fixture.writer());
    assert_eq!(fixture.calls(), "FIXED\n");
    assert_eq!(report["status"], "applied", "{report}");
    assert_eq!(fixture.f.probe.borrow().adds, 1);
    assert_eq!(
        fixture
            .f
            .reopen_fixed()
            .current()
            .unwrap()
            .record("R")
            .unwrap()
            .tags,
        ["original"]
    );
}

#[test]
fn registration_readback_requires_complete_revision_not_only_logical_manifest() {
    use fixture::ReplaceFixture::{
        SaveWithDifferentObject, SaveWithTrailingNewline, SaveWithoutReceipt,
    };
    for (outcome, expected, observed_id) in [
        (SaveWithTrailingNewline, "unknown", "CREATED-1"),
        (SaveWithDifferentObject, "unknown", "SUBSTITUTE"),
        (SaveWithoutReceipt, "applied", "CREATED-1"),
    ] {
        let fixture = Mailbox::new();
        fixture.f.probe.borrow_mut().replacement = Some(outcome);
        let report = fixture.apply_register(ADD_EVIDENCE, fixture.f.reopen_fixed());
        assert_eq!(report["operations"][0]["status"], expected, "{report}");
        let read = fixture.f.reopen_fixed().current().unwrap();
        assert_eq!(
            read.record("R").unwrap().versions[0]
                .file
                .as_ref()
                .unwrap()
                .locator,
            observed_id
        );
        assert_eq!(
            report["operations"][0]["evidence"]["object"]["itemId"],
            observed_id
        );
        if expected == "unknown" {
            assert_eq!(report["operations"][1]["status"], "not-executed");
            assert_eq!(
                fs::read(&fixture.index).unwrap().ends_with(b"\n"),
                matches!(outcome, SaveWithTrailingNewline)
            );
            assert_eq!(fixture.f.probe.borrow().replacements, 1);
        } else {
            assert_eq!(report["operations"][1]["status"], "applied", "{report}");
            assert_eq!(fixture.f.probe.borrow().replacements, 2);
        }
    }
}
