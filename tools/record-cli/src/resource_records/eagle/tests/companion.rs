//! Real mailbox exchange and Node companion, with no running Eagle or network.

mod guards;
mod lifecycle;

use super::{super::service::Companion, *};
use std::process::{Child, Command};

const REGISTER: &str = "library_id: fixture
operations:
  - {action: register, ref: R@v1, source: unique-file-name.png, title: Original, tags: [original]}
  - {action: metadata-update, id: R, expected: {tags: [original]}, set: {tags: [updated]}}
";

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
            .fixed(&json!({"schemaVersion":1,"libraryId":"fixture","resources":[],"relations":[]}));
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

    fn host(&self, mode: &str) -> Host {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/eagle-fixed-index-service.cjs");
        let child = Command::new("node")
            .arg(script)
            .arg(&self.config)
            .arg(&self.index)
            .arg(mode)
            .spawn()
            .expect("Node is required for the offline Eagle companion fixture");
        let host = Host(child);
        wait_file(&self.f.tmp.path().join("host-ready"));
        host
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.f.tmp.path().join("sdk-calls")).unwrap_or_default()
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

    fn apply(&self, mut adapter: Eagle) -> Value {
        let target = Target {
            library_id: "fixture".into(),
            library_path: self.f.probe.borrow().path.clone(),
        };
        let report = batch::apply(
            &Request::parse(REGISTER).unwrap(),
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
    let _host = fixture.host("normal");
    let before = sha(&fs::read(&fixture.index).unwrap());
    let report = fixture.apply(fixture.writer());
    assert_eq!(report["status"], "applied", "{report}");
    let read = fixture.f.reopen_fixed().current().unwrap();
    assert_eq!(read.record("R").unwrap().tags, ["updated"]);
    assert_eq!(read.revision, sha(&fs::read(&fixture.index).unwrap()));
    assert_ne!(read.revision, before);
    assert_eq!(report["operations"][1]["evidence"]["itemId"], "FIXED");
    assert_eq!(fixture.calls(), "FIXED\nFIXED\n");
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
    let report = fixture.apply(writer);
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

    let _host = fixture.host("normal");
    let report = fixture.apply(fixture.writer());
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
        ["updated"]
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
        let report = fixture.apply(fixture.f.reopen_fixed());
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
