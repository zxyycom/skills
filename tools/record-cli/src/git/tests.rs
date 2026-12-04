mod file_mode;

use super::*;

fn git_fixture(root: &std::path::Path, args: &[&str]) -> Vec<u8> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[test]
fn local_paths_convert_to_git_spelling_without_weakening_raw_output_validation() {
    let local = PathBuf::from("docs").join("nested").join("record.md");
    assert_eq!(git_path(&local).unwrap(), "docs/nested/record.md");
    for invalid in [
        "",
        "../record.md",
        "docs/../record.md",
        "/absolute",
        "docs//record.md",
    ] {
        assert!(
            git_path(std::path::Path::new(invalid)).is_err(),
            "{invalid}"
        );
    }
    assert_raw_git_paths();
    #[cfg(windows)]
    assert_eq!(
        git_path(std::path::Path::new(r"docs\record.md")).unwrap(),
        "docs/record.md"
    );
    #[cfg(not(windows))]
    {
        assert!(git_path(std::path::Path::new(r"docs\record.md")).is_err());
        for valid in [
            "docs/file:stream",
            "docs/NUL",
            "docs/con.txt",
            "docs/Lpt1.log",
        ] {
            assert_eq!(git_path(std::path::Path::new(valid)).unwrap(), valid);
        }
    }
}

/// Raw Git records retain their own POSIX path validation, independent of local paths.
fn assert_raw_git_paths() {
    let oid = "a".repeat(40);
    for name in [r"docs\record.md", r"docs\..\record.md"] {
        let record = format!("100644 {oid} 0\t{name}");
        assert!(parse_pending_entry(record.as_bytes()).is_err(), "{name}");
    }
    for name in ["docs/file:stream", "docs/NUL", "docs/con.txt"] {
        let record = format!("100644 {oid} 0\t{name}");
        assert!(parse_pending_entry(record.as_bytes()).is_ok(), "{name}");
    }
}

#[test]
fn batch_reads_only_selected_objects_and_literal_scopes() {
    command::check_git_context().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let raw = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/git/fixtures/baseline");
    let selected_name = "space 中文/000 [x].md";
    let path = PathBuf::from(selected_name);
    std::fs::create_dir(root.join(path.parent().unwrap())).unwrap();
    std::fs::copy(raw.join(&path), root.join(&path)).unwrap();
    std::fs::copy(raw.join("unselected"), root.join("unselected")).unwrap();
    git_fixture(root, &["init", "-q", "--object-format=sha1", "--template="]);
    git_fixture(root, &["add", "--", selected_name]);
    // Record the unselected blob's ID without ever writing its payload.
    git_fixture(
        root,
        &["update-index", "--add", "--info-only", "--", "unselected"],
    );
    let tree = String::from_utf8(git_fixture(root, &["write-tree", "--missing-ok"])).unwrap();
    let revision = String::from_utf8(git_fixture(
        root,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit-tree",
            "--no-gpg-sign",
            tree.trim(),
            "-m",
            "fixture",
        ],
    ))
    .unwrap();
    let revision = revision.trim();
    let selected = read_revision_files(root, revision, std::slice::from_ref(&path)).unwrap();
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[&path].1, b"same content");
    assert!(read_revision_files(root, revision, &[path, PathBuf::from("unselected")]).is_err());
}

#[test]
fn batch_parser_rejects_bad_protocol_and_forged_payload() {
    let sha1 = "ce013625030ba8dba906f756967f9e9ca394464a".to_owned();
    let sha256 = "2cf8d83d9ee29543b34a87727421fdecb7e3f3a183d337639025de576db9ebb4".to_owned();
    for oid in [&sha1, &sha256] {
        let valid = format!("{oid} blob 6\nhello\n\n");
        assert_eq!(
            parse_batch(&[oid], valid.as_bytes()).unwrap()[oid],
            b"hello\n"
        );
        for invalid in [
            format!("{oid} blob 6\nhello\n"),
            format!("{oid} blob 6\nhello!\n"),
        ] {
            assert!(
                parse_batch(&[oid], invalid.as_bytes()).is_err(),
                "{invalid:?}"
            );
        }
    }
}

#[test]
fn sha256_batch_and_budget_fallback_preserve_selected_content() {
    command::check_git_context().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git_fixture(
        root,
        &["init", "-q", "--object-format=sha256", "--template="],
    );
    std::fs::write(root.join("first"), b"hello\n").unwrap();
    std::fs::write(root.join("second"), b"other content\n").unwrap();
    git_fixture(
        root,
        &["-c", "core.autocrlf=false", "add", "--", "first", "second"],
    );
    let expected = "2cf8d83d9ee29543b34a87727421fdecb7e3f3a183d337639025de576db9ebb4";
    let pending = read_pending(root).unwrap();
    assert_eq!(
        pending
            .entries
            .iter()
            .find(|e| e.path == std::path::Path::new("first"))
            .unwrap()
            .oid,
        expected
    );
    let paths = [PathBuf::from("first"), PathBuf::from("second")];
    let oids: Vec<_> = paths
        .iter()
        .map(|path| {
            pending
                .entries
                .iter()
                .find(|entry| &entry.path == path)
                .unwrap()
                .oid
                .clone()
        })
        .collect();
    let recovered = read_blobs_with_budget(root, &oids, 32).unwrap();
    assert_eq!(recovered.len(), 2);
    assert_eq!(recovered[expected], b"hello\n");
    assert_eq!(recovered[&oids[1]], b"other content\n");
}

#[test]
fn sha1_collision_detection_is_enabled_and_rejected() {
    let sample = include_bytes!("fixtures/sha-mbles-1.bin");
    assert!(matches!(
        blob::checked_sha1(b"", sample),
        Err(GitError::InvalidOutput("SHA-1 collision detected"))
    ));
    assert_eq!(
        blob::checked_sha1(b"blob 6\0", b"hello\n").unwrap(),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );
}
