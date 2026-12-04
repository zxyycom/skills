use super::*;

fn literal_fixture() -> tempfile::TempDir {
    let d = fixture();
    write(
        d.path(),
        "dash",
        "---\nschemaVersion: 1\nkind: collection\nid: -Base\ntitle: dash\n---\nline one\nline two --help\n",
    );
    assert!(
        run(d.path(), &["maintenance", "rebuild-index", "--apply"])
            .0
            .status
            .success()
    );
    d
}

#[test]
fn literal_search_matches_across_lines() {
    let d = literal_fixture();
    let query = "line one\nline two";
    let indexed = successful_result(d.path(), &["show", "--query", query]);
    assert_eq!(indexed["total"], 0);
    assert_eq!(indexed["coverage"], "index");
    let body = successful_result(d.path(), &["show", "--body", "--query", query]);
    assert_eq!(body["total"], 1);
    assert_eq!(body["coverage"], "index-and-markdown-body");
    assert_eq!(
        body["hits"],
        serde_json::json!([{"id":"-Base","ref":"-Base","fields":["body"]}])
    );
}

fn assert_parameter_error(output: Output, command: &str, diagnostic: &str) {
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["command"], command, "{envelope}");
    assert_eq!(envelope["ok"], false, "{envelope}");
    assert!(
        envelope["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains(diagnostic)),
        "{envelope}"
    );
}

#[cfg(any(unix, windows))]
#[test]
fn non_unicode_arguments_use_normal_parameter_diagnostics() {
    #[cfg(unix)]
    let invalid = {
        use std::os::unix::ffi::OsStringExt;
        std::ffi::OsString::from_vec(vec![0xff])
    };
    #[cfg(windows)]
    let invalid = {
        use std::os::windows::ffi::OsStringExt;
        std::ffi::OsString::from_wide(&[0xd800])
    };
    let binary = env!("CARGO_BIN_EXE_resource-records");
    let json = Command::new(binary)
        .args(["--root", "show", "show", "--tag"])
        .arg(&invalid)
        .arg("--json")
        .output()
        .unwrap();
    assert_parameter_error(json, "show", "--tag value must be valid Unicode");
}

#[test]
fn closed_stdout_after_sync_reports_committed_state_without_panic() {
    use std::process::Stdio;
    let d = fixture();
    let p = d.path();
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let child = Command::new(env!("CARGO_BIN_EXE_resource-records"))
        .args(["maintenance", "rebuild-index", "--apply"])
        .arg("--root")
        .arg(p)
        .arg("--json")
        .stdout(Stdio::from(writer))
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_ne!(out.status.code(), Some(101), "must not panic: {err}");
    assert!(!out.status.success(), "closed output must be reported");
    assert!(
        err.contains("index") && err.contains("committed"),
        "must report committed index state: {err}"
    );
    assert!(
        err.contains("maintenance"),
        "must suggest how to confirm or recover index state: {err}"
    );
    assert!(run(p, &["maintenance", "check-index"]).0.status.success());
}
