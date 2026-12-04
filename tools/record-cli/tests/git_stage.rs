use record_cli::git::read_selected;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn git(root: &Path, args: &[&str]) -> Vec<u8> {
    let mut command = Command::new("git");
    // Pending blob assertions compare fixture bytes, not user-specific Git text filters.
    command
        .arg("-C")
        .arg(root)
        .args(["-c", "core.autocrlf=false"]);
    if args.first() == Some(&"commit") {
        command.args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "maintenance.auto=false",
            "-c",
            "core.hooksPath=.git/fixture-hooks",
            "-c",
            "commit.gpgSign=false",
        ]);
    }
    let output = command.args(args).output().unwrap();
    assert!(
        output.status.success(),
        "git failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

/// Compare real pending blobs independently of the product reader, one response per fixture path.
fn assert_pending_blobs(root: &Path, expected: &[(&str, &[u8])]) {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        for (path, _) in expected {
            writeln!(stdin, ":{path}").unwrap();
        }
    }
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut bytes = output.stdout.as_slice();
    for (path, payload) in expected {
        let mut frame = bytes.splitn(2, |byte| *byte == b'\n');
        let header = frame.next().unwrap();
        let rest = frame
            .next()
            .unwrap_or_else(|| panic!("missing Git batch header for {path}"));
        assert!(
            header.ends_with(format!(" blob {}", payload.len()).as_bytes()),
            "{path}: {}",
            String::from_utf8_lossy(header)
        );
        let (actual, framed) = rest.split_at(payload.len());
        assert_eq!(actual, *payload, "{path}");
        bytes = framed
            .strip_prefix(b"\n")
            .unwrap_or_else(|| panic!("missing Git batch separator for {path}"));
    }
    assert!(bytes.is_empty());
}

fn commit_fixture(root: &Path) {
    git(root, &["init", "-q"]);
    git(root, &["add", "--all"]);
    git(root, &["commit", "-qm", "baseline"]);
}

/// A real pending index for scenarios that neither read nor compare HEAD.
fn pending_fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q"]);
    fs::write(root.join("selected"), b"pending\n").unwrap();
    git(root, &["add", "--", "selected"]);
    dir
}

#[path = "git_stage/publish_git.rs"]
mod publish_git;
#[path = "git_stage/read_git.rs"]
mod read_git;
#[path = "git_stage/stage_decision_fixture.rs"]
mod stage_decision_fixture;
#[path = "git_stage/stage_decision_pending.rs"]
mod stage_decision_pending;
#[path = "git_stage/stage_index.rs"]
mod stage_index;
#[path = "git_stage/stage_investigation_fixture.rs"]
mod stage_investigation_fixture;
#[path = "git_stage/stage_investigation_resources.rs"]
mod stage_investigation_resources;
#[cfg(unix)]
#[path = "git_stage/stage_investigation_sources.rs"]
mod stage_investigation_sources;
