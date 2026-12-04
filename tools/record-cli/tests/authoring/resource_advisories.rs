use super::ready_report;
use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const ID: &str = "261106-advisory";
const DIR: &str = "docs/investigations";

fn fixture(files: &[(&str, Vec<u8>)]) -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join(DIR);
    let resources = directory.join("_resources").join(ID);
    fs::create_dir_all(&resources).unwrap();
    let mut links = Vec::new();
    for (name, bytes) in files {
        fs::write(resources.join(name), bytes).unwrap();
        links.push(format!("- [{name}](./_resources/{ID}/{name})"));
    }
    links.sort();
    let body = ready_report(
        ID,
        "relations: []",
        &format!("\n## 随附资源\n\n{}\n", links.join("\n")),
    );
    fs::write(directory.join(format!("_candidate.{ID}")), body).unwrap();
    temp
}
fn invoke(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_investigation-report"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}
fn success(output: &Output) -> Value {
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
fn codes(review: &Value) -> Vec<&str> {
    review["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["code"].as_str().unwrap())
        .collect()
}
#[test]
fn resource_warnings_do_not_block_publication_or_change_resource_bytes() {
    let data = vec![0x61; 65536];
    let temp = fixture(&[("large.txt", data.clone())]);
    let published = success(&invoke(temp.path(), &["publish", ID, "--json"]));
    assert!(
        codes(&published["result"]["resourceReview"]).contains(&"resource-high-compressibility")
    );
    assert!(temp.path().join(DIR).join(format!("{ID}.md")).exists());
    assert!(
        temp.path()
            .join(DIR)
            .join("investigation-index.json")
            .is_file()
    );
    assert_eq!(
        fs::read(
            temp.path()
                .join(DIR)
                .join("_resources")
                .join(ID)
                .join("large.txt")
        )
        .unwrap(),
        data
    );
}
