use super::*;

#[test]
fn published_resource_owner_move_rewrites_shared_links_and_rejects_shared_discard() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("investigations");
    std::fs::create_dir_all(c.join("_resources/261106-old/nested")).unwrap();
    std::fs::write(c.join("_resources/261106-old/nested/file.txt"), b"bytes").unwrap();
    let owner = report("261106-old", true);
    let reference = report("261106-next", false)
        + "\n## 随附资源\n- [shared](./_resources/261106-old/nested/file.txt)\n";
    publish_fixture(
        &c,
        &[
            ("261106-old", "old.md", owner),
            ("261106-next", "next.md", reference),
        ],
    );
    let out = run(
        dir.path(),
        &mut op(Action::Discard {
            confirm_recorded: false,
            delete_owned_resources: true,
        }),
    );
    assert!(!out.committed);
    assert!(c.join("_resources/261106-old/nested/file.txt").exists());
    let out = run(
        dir.path(),
        &mut op(Action::Rename {
            target: "new".into(),
            confirm_recorded_report: false,
            confirm_recorded_candidate: false,
        }),
    );
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert!(out.committed);
    assert_eq!(
        std::fs::read(c.join("_resources/261106-new/nested/file.txt")).unwrap(),
        b"bytes"
    );
    assert!(
        std::fs::read_to_string(c.join("next.md"))
            .unwrap()
            .contains("_resources/261106-new/nested/file.txt")
    );
    assert!(!c.join("_resources/261106-old").exists());
    let snapshot: serde_json::Value =
        serde_json::from_slice(&std::fs::read(c.join("investigation-index.json")).unwrap())
            .unwrap();
    assert_eq!(
        snapshot["entries"]["261106-next"]["resourceIds"],
        serde_json::json!(["261106-new/nested/file.txt"])
    );
}
#[test]
fn ignored_owner_file_is_never_deleted_as_managed_resource() {
    let dir = tempfile::tempdir().unwrap();
    let git = std::process::Command::new("git")
        .arg("-C")
        .arg(dir.path())
        .args(["init", "-q"])
        .status()
        .unwrap();
    assert!(git.success());
    std::fs::write(dir.path().join(".gitignore"), "*.secret\n").unwrap();
    let c = dir.path().join("investigations");
    std::fs::create_dir_all(c.join("_resources/261106-old")).unwrap();
    std::fs::write(c.join("_candidate.old"), report("261106-old", false)).unwrap();
    std::fs::write(c.join("_resources/261106-old/private.secret"), b"keep").unwrap();
    let out = run(
        dir.path(),
        &mut op(Action::Discard {
            confirm_recorded: true,
            delete_owned_resources: true,
        }),
    );
    assert!(!out.committed);
    assert_eq!(
        std::fs::read(c.join("_resources/261106-old/private.secret")).unwrap(),
        b"keep"
    );
    assert!(c.join("_candidate.old").exists());
}

#[cfg(unix)]
#[test]
fn cli_rename_reports_resource_move_before_later_write_failure() {
    use std::os::unix::process::CommandExt;
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("investigations");
    let old = c.join("_resources/261106-old/nested/file.txt");
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    std::fs::write(&old, b"evidence").unwrap();
    let original = report("261106-old", true);
    publish_fixture(&c, &[("261106-old", "old.md", original.clone())]);
    let index = std::fs::read(c.join("investigation-index.json")).unwrap();
    let request = dir.path().join("rename-failure.yaml");
    std::fs::write(&request, "operations:\n  - action: rename\n    selector: 261106-old\n    to: new\n  - action: discard\n    selector: 261106-old\n").unwrap();
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_investigation-report"));
    command
        .args(["batch", "--request-file"])
        .arg(&request)
        .arg("--root")
        .arg(dir.path())
        .args([
            "--investigations-dir",
            "investigations",
            "--apply",
            "--json",
        ]);
    unsafe {
        command.pre_exec(|| {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            let limit = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::setrlimit(libc::RLIMIT_FSIZE, &limit) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let output = command.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let response: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(response["ok"], false);
    assert_eq!(
        response["result"]["operations"][1]["status"],
        "not-executed"
    );
    assert_eq!(
        response["result"]["operations"][0]["result"]["changed"],
        true
    );
    assert_eq!(
        response["result"]["operations"][0]["result"]["committed"],
        false
    );
    assert_eq!(response["version"], 2);
    assert_eq!(
        response["result"]["operations"][0]["result"]["writtenPaths"],
        serde_json::json!([
            "investigations/_resources/261106-old",
            "investigations/_resources/261106-new",
            "investigations/new.md"
        ])
    );
    assert_eq!(
        response["result"]["operations"][0]["result"]["unknownPaths"],
        serde_json::json!(["investigations/new.md"])
    );
    assert_eq!(
        response["result"]["operations"][0]["diagnostics"][0]["operation"],
        "write"
    );
    assert_eq!(
        response["result"]["operations"][0]["diagnostics"][0]["path"],
        "investigations/new.md"
    );
    assert_eq!(std::fs::read(c.join("new.md")).unwrap(), b"");
    assert!(!old.exists());
    assert_eq!(
        std::fs::read(c.join("_resources/261106-new/nested/file.txt")).unwrap(),
        b"evidence"
    );
    assert_eq!(std::fs::read_to_string(c.join("old.md")).unwrap(), original);
    assert_eq!(
        std::fs::read(c.join("investigation-index.json")).unwrap(),
        index
    );
}
