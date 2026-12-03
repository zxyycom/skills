use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

pub const ITEM: &str = "SYNTHETIC-IMPORT-1";
pub const SOURCE: &str = "登记原件.bin";
const BYTES: &[u8] = b"synthetic\x00original\xff";
const TIMEOUT: Duration = Duration::from_secs(20);
const CHILD_PORT: &str = "RECORD_CLI_TEST_NATIVE_IMPORT_CHILD_PORT";
const CHILD_NODE: &str = concat!(
    "resource_records::cli::entry::native_import_tests::",
    "blocked_native_add_excludes_same_key_but_leaves_another_cli_free_to_edit"
);

// The child re-enters one existing libtest node. Its stdin carries only the
// synthetic public CLI arguments; successful dispatch exits before libtest's summary.
pub(super) fn dispatch_child_if_requested() {
    if let Some(port) = std::env::var_os(CHILD_PORT) {
        let port = port.to_str().unwrap().parse().unwrap();
        let argv: Vec<String> = serde_json::from_reader(std::io::stdin().lock()).unwrap();
        crate::resource_records::eagle::set_native_fixture_port(port);
        std::process::exit(super::super::run_argv(
            argv.into_iter().map(Into::into).collect(),
        ));
    }
}

pub struct Fixture {
    server: Process,
    events: mpsc::Receiver<Value>,
    root: tempfile::TempDir,
    index: PathBuf,
    port: u16,
}

impl Fixture {
    pub fn new() -> Self {
        let root = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
        let index = root.path().join("main.json");
        let fixture_root = root.path();
        fs::write(fixture_root.join(SOURCE), BYTES).unwrap();
        fs::write(&index, json!({"schemaVersion":2,"libraryId":"demo","idHighWater":0,
            "relations":[],"receipts":{},"currentByLineage":{"A":"A@v1"},"resources":[{
                "id":"A","title":"A","lineageId":"A","body":"","versions":[{
                    "id":"v1","parent":null,"snapshot":{"title":"A","tags":[],"collections":[],"uses":[],"body":""}
                }]
            }] }).to_string()).unwrap();

        let mut server = Process(
            Command::new("node")
                .arg(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/tests/fixtures/eagle-native-import.cjs"
                ))
                .arg(fixture_root)
                .env("LOCALAPPDATA", fixture_root.join("LocalAppData"))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .expect("spawn synthetic native service"),
        );
        let stdout = server.0.stdout.take().unwrap();
        let (tx, events) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let value = serde_json::from_str(&line.unwrap()).expect("fixture event JSON");
                if tx.send(value).is_err() {
                    break;
                }
            }
        });
        let ready = next_event(&events);
        assert_eq!(ready["event"], "ready");
        let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
        Self {
            server,
            events,
            root,
            index,
            port,
        }
    }

    pub fn event(&self) -> Value {
        next_event(&self.events)
    }

    pub fn command(&mut self, command: &str) {
        writeln!(self.server.0.stdin.as_mut().unwrap(), "{command}").unwrap();
    }

    pub fn stats(&mut self) -> Value {
        self.command("stats");
        let stats = self.event();
        assert_eq!(stats["faults"], 0);
        assert_eq!(stats["writes"], 0, "original service is read-only");
        stats
    }

    pub fn await_add(&self) -> Value {
        let value = self.event();
        assert_eq!(value["event"], "added");
        assert_eq!(value["itemId"], ITEM);
        assert_eq!(value["filename"], SOURCE);
        assert_eq!(value["sha256"], format!("{:x}", Sha256::digest(BYTES)));
        value
    }

    pub fn write_request(&self, name: &str, yaml: &str) -> PathBuf {
        let path = self.root.path().join(format!("{name}.yaml"));
        fs::write(&path, yaml).unwrap();
        path
    }

    pub fn registration_yaml(&self) -> String {
        format!(
            "library_id: demo\noperations:\n- action: register\n  target_id: auto\n  request_id: native-import\n  title: Original\n  source: {SOURCE}\n"
        )
    }

    pub fn registration(&self) -> PathBuf {
        self.write_request("register", &self.registration_yaml())
    }

    pub fn index_bytes(&self) -> Vec<u8> {
        fs::read(&self.index).unwrap()
    }

    pub fn record(&self, id: &str) -> Value {
        let manifest: Value = serde_json::from_slice(&self.index_bytes()).unwrap();
        manifest["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|record| record["id"] == id)
            .unwrap_or_else(|| panic!("record {id} not in the local index"))
            .clone()
    }

    pub fn hold_edit(&self) -> File {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(self.index.with_file_name("main.json.rr-edit.lock"))
            .unwrap();
        file.try_lock()
            .expect("the CLI must have released the edit lock before native Add");
        file
    }

    pub fn only_import_receipt(&self) -> Value {
        let matches = fs::read_dir(self.root.path())
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| {
                let name = entry.file_name();
                let name = name.to_str().unwrap();
                name.starts_with("main.json.rr-import-") && name.ends_with(".json")
            })
            .collect::<Vec<_>>();
        assert_eq!(matches.len(), 1);
        serde_json::from_slice(&fs::read(matches[0].path()).unwrap()).unwrap()
    }

    pub fn start_batch(&self, request: &Path) -> Process {
        let root = self.root.path();
        let library = root.join("A.library");
        let argv = [
            "--json",
            "--adapter",
            "eagle",
            "--library",
            library.to_str().unwrap(),
            "--library-id",
            "demo",
            "--index-path",
            self.index.to_str().unwrap(),
            "batch",
            "--apply",
            "--request-file",
            request.to_str().unwrap(),
        ];
        let mut child = Process(
            Command::new(std::env::current_exe().unwrap())
                .args(["--exact", CHILD_NODE, "--format", "terse", "--nocapture"])
                .current_dir(root)
                .env(CHILD_PORT, self.port.to_string())
                .env("LOCALAPPDATA", root.join("LocalAppData"))
                .env_remove("EAGLE_REPLACE_TOKEN")
                .env_remove("RESOURCE_RECORDS_EAGLE_TRIAL_LIBRARY")
                .env_remove("RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        serde_json::to_writer(child.0.stdin.take().unwrap(), &argv).unwrap();
        child
    }

    pub fn batch(&self, request: &Path, code: i32) -> Value {
        self.start_batch(request).result(code)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // EOF lets the substitute close both listeners and its private session.
        drop(self.server.0.stdin.take());
        self.server.wait();
    }
}

fn next_event(events: &mpsc::Receiver<Value>) -> Value {
    events
        .recv_timeout(TIMEOUT)
        .expect("expected a synthetic service event")
}

pub struct Process(Child);

impl Process {
    fn wait(&mut self) -> std::process::ExitStatus {
        let until = Instant::now() + TIMEOUT;
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status;
            }
            if Instant::now() >= until {
                let _ = self.0.kill();
                return self.0.wait().unwrap();
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn result(mut self, code: i32) -> Value {
        use std::io::Read;
        let mut stdout = self.0.stdout.take().unwrap();
        let mut stderr = self.0.stderr.take().unwrap();
        let output = thread::spawn(move || {
            let mut out = Vec::new();
            let mut err = Vec::new();
            stdout.read_to_end(&mut out).unwrap();
            stderr.read_to_end(&mut err).unwrap();
            (out, err)
        });
        let status = self.wait();
        let (out, err) = output.join().unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(
            status.code(),
            Some(code),
            "{text}; stderr: {}",
            String::from_utf8_lossy(&err)
        );
        assert!(err.is_empty(), "CLI must keep its JSON result on stdout");
        let mut lines = text.lines().filter(|line| !line.is_empty());
        assert_eq!(lines.next(), Some("running 1 test"), "{text}");
        let envelope: Value = serde_json::from_str(lines.next().expect("CLI JSON")).unwrap();
        assert_eq!(lines.next(), None, "{text}");
        assert_eq!(envelope["ok"], code == 0);
        assert!(envelope["result"].is_object(), "{envelope}");
        envelope["result"].clone()
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn operation(report: &Value) -> &Value {
    &report["operations"][0]
}

pub fn evidence(report: &Value) -> &Value {
    &operation(report)["evidence"]
}

pub fn assert_binding(evidence: &Value, add: &Value) {
    assert_eq!(evidence["importStatus"], "confirmed", "{evidence}");
    assert_eq!(evidence["localCommitted"], true);
    assert_eq!(evidence["indexPublished"], false);
    assert_eq!(evidence["itemId"], ITEM);
    assert_eq!(evidence["result"]["ref"], "1@v1");
    assert_eq!(evidence["filename"], SOURCE);
    assert_eq!(evidence["sha256"], add["sha256"]);
    let digest = Sha256::digest(evidence["registrationKey"].as_str().unwrap());
    assert_eq!(add["marker"], format!("rr-registration-{digest:x}"));
}
