use super::ready_report;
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

#[path = "ir_cli_contract/collection.rs"]
mod collection;
