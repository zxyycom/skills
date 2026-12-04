use super::*;

#[cfg(unix)]
#[test]
fn investigation_candidate_referenced_symlink_is_a_resource_issue() {
    use std::{fs, process::Command};
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("docs").join("investigations");
    let owner = dir.join("_resources").join("260101-one");
    fs::create_dir_all(&owner).unwrap();
    let text = "---\ntitle: \"A title\"\nid: \"260101-one\"\nformedAt: \"2026-01-01T00:00:00Z\"\nquestion: \"A question\"\ntags:\n  - \"topic\"\nrelations: []\n---\n\n## 形成时背景\n背景\n\n## 调查目的\n目的\n\n## 调查范围与依据\n范围\n\n## 调查结果与边界\n结果\n\n## 随附资源\n- [证据](./_resources/260101-one/evidence.txt)\n";
    fs::write(dir.join("_candidate.260101-one"), text).unwrap();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("outside.txt");
    fs::write(&target, b"synthetic external evidence").unwrap();
    std::os::unix::fs::symlink(&target, owner.join("evidence.txt")).unwrap();
    assert!(
        Command::new("git")
            .current_dir(root.path())
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success()
    );
    let handle = record_cli::source::open_root(root.path()).unwrap();
    let (items, _) = iq::candidates(&handle, "docs/investigations", None).unwrap();
    assert!(!items[0].readiness.resource_ready);
    assert!(
        items[0]
            .errors
            .iter()
            .any(|error| error.contains("must not traverse or target a symbolic link"))
    );
}

#[test]
fn investigation_candidate_reports_resource_case_mismatch_without_accepting_alias() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("docs/investigations");
    let owner = dir.join("_resources/260101-one");
    fs::create_dir_all(&owner).unwrap();
    let text = "---\ntitle: \"A title\"\nid: \"260101-one\"\nformedAt: \"2026-01-01T00:00:00Z\"\nquestion: \"A question\"\ntags:\n  - \"topic\"\nrelations: []\n---\n\n## 形成时背景\n背景\n\n## 调查目的\n目的\n\n## 调查范围与依据\n范围\n\n## 调查结果与边界\n结果\n\n## 随附资源\n- [证据](./_resources/260101-one/evidence.txt)\n";
    fs::write(dir.join("_candidate.260101-one"), text).unwrap();
    fs::write(owner.join("Evidence.txt"), "evidence").unwrap();
    let handle = record_cli::source::open_root(root.path()).unwrap();
    let (items, _) = iq::candidates(&handle, "docs/investigations", None).unwrap();
    assert!(!items[0].readiness.resource_ready);
    assert!(
        items[0]
            .errors
            .iter()
            .any(|error| error.contains("must match actual path casing; found \"Evidence.txt\""))
    );
}

#[test]
fn investigation_candidate_resource_owner_matches_id_not_prefix() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("docs/investigations");
    fs::create_dir_all(dir.join("_resources/260101-one-more")).unwrap();
    let text = "---\ntitle: \"Title\"\nid: \"260101-one\"\nformedAt: \"2026-01-01T00:00:00Z\"\nquestion: \"Question\"\ntags:\n  - \"topic\"\nrelations: []\n---\n\n## 形成时背景\n背景\n\n## 调查目的\n目的\n\n## 调查范围与依据\n范围\n\n## 调查结果与边界\n结果\n";
    fs::write(dir.join("_candidate.260101-one"), text).unwrap();
    fs::write(
        dir.join("_candidate.260101-one-more"),
        text.replace("260101-one", "260101-one-more"),
    )
    .unwrap();
    fs::write(
        dir.join("_resources/260101-one-more/unreferenced.txt"),
        b"resource",
    )
    .unwrap();
    let handle = record_cli::source::open_root(root.path()).unwrap();
    let (items, _) = iq::candidates(&handle, "docs/investigations", None).unwrap();
    let one = items.iter().find(|item| item.id == "260101-one").unwrap();
    let longer = items
        .iter()
        .find(|item| item.id == "260101-one-more")
        .unwrap();
    assert!(one.readiness.resource_ready);
    assert!(!longer.readiness.resource_ready);
}
