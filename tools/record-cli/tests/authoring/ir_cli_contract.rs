use super::{batch, ready_report};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_investigation-report"))
        .args(args)
        .args(["--root", root.to_str().unwrap(), "--json"])
        .output()
        .unwrap()
}

fn new(root: &Path, name: &str, relations: Option<serde_json::Value>) -> Output {
    let mut action = serde_json::json!({"action":"new", "name":name, "title":"Example", "question":"Question", "tags":["test"], "formed_at":"2026-11-06T12:00:00Z"});
    if let Some(relations) = relations {
        action["relations"] = relations;
    }
    batch(env!("CARGO_BIN_EXE_investigation-report"), root, action)
}

fn candidate_names(root: &Path) -> Vec<std::ffi::OsString> {
    let mut names: Vec<_> = fs::read_dir(root.join("docs/investigations"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    names
}

#[path = "ir_cli_contract/collection.rs"]
mod collection;
#[path = "ir_cli_contract/creation.rs"]
mod creation;
