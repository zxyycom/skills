use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn invoke(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_investigation-report"))
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap()
}
fn parse(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap()
}
fn source(root: &Path, dir: &str, name: &str) {
    let directory = root.join(dir);
    fs::create_dir_all(&directory).unwrap();
    let id = format!("260101-{name}");
    let fingerprint = format!("sha256:{}", "0".repeat(64));
    let path = directory.join("investigation-index.json");
    let mut index: Value = if path.exists() {
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap()
    } else {
        json!({"schemaVersion":4,"namespace":"investigations","definitionVersion":11,"metadata":{},"sourceRevision":{"metadata":fingerprint,"entries":{}},"entries":{}})
    };
    index["sourceRevision"]["entries"][&id] = json!(fingerprint);
    index["entries"][&id] = json!({"name":name,"sourcePath":format!("{name}.md"),"title":"Shared marker","formedAt":"2026-01-01T00:00:00Z","question":"Question","tags":["test"],"relations":[],"resourceIds":[]});
    fs::write(
        directory.join("investigation-index.json"),
        serde_json::to_vec(&index).unwrap(),
    )
    .unwrap();
    fs::write(
        directory.join(format!("{name}.md")),
        format!("---\ntitle: \"Shared marker\"\nid: \"{id}\"\n---\nneedle in body\n"),
    )
    .unwrap();
}
fn setup() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    source(&temp.path().join("first"), "research/reports", "a");
    source(&temp.path().join("second"), "notes/reports", "b");
    fs::create_dir(temp.path().join(".local")).unwrap();
    fs::write(temp.path().join(".local/.investigation-report.local.json"), r#"{"defaultKey":"related","sources":{"related":[{"root":"../first","investigationsDir":"research/reports"},{"root":"../second","investigationsDir":"notes/reports"}]}}"#).unwrap();
    temp
}
fn successful(output: &Output) -> Value {
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let value = parse(output);
    assert_eq!(value["ok"], true, "{value}");
    value
}

#[test]
fn invalid_default_configuration_does_not_fall_back_to_single_source() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    source(cwd, "docs/investigations", "fallback");
    fs::write(cwd.join(".investigation-report.json"), "invalid").unwrap();
    let output = invoke(cwd, &["show", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(parse(&output)["error"]["code"], "config-error");
}

#[test]
fn content_preview_preserves_raw_utf16_in_success_and_partial_failure() {
    use serde::Deserialize;
    #[derive(Deserialize)]
    struct Envelope {
        result: Group,
    }
    #[derive(Deserialize)]
    struct Group {
        sources: Vec<Source>,
    }
    #[derive(Deserialize)]
    struct Source {
        result: Option<Content>,
    }
    #[derive(Deserialize)]
    struct Content {
        entries: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        previews: Vec<Preview>,
    }
    #[derive(Deserialize)]
    struct Preview {
        line: usize,
        preview: Box<serde_json::value::RawValue>,
    }

    let temp = setup();
    // x + 23,998 a's + emoji = 24,001 UTF-16 units. The 24,000-unit
    // preview ends after the emoji's high surrogate, before its low surrogate.
    let prefix = format!("x{}", "a".repeat(23998));
    fs::write(
        temp.path().join("first/research/reports/a.md"),
        format!("---\ntitle: \"Shared marker\"\nid: \"260101-a\"\n---\n{prefix}😀\n"),
    )
    .unwrap();
    for failure in [false, true] {
        if failure {
            fs::remove_file(
                temp.path()
                    .join("second/notes/reports/investigation-index.json"),
            )
            .unwrap();
        }
        let output = invoke(temp.path(), &["show", "--query", "x", "--json"]);
        assert_eq!(
            output.status.code(),
            Some(if failure { 1 } else { 0 }),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        // Deserialize only the preview as RawValue: a normal Rust String cannot
        // represent the deliberately unpaired UTF-16 unit in this JSON string.
        let envelope: Envelope = serde_json::from_slice(&output.stdout).unwrap();
        let entries = &envelope.result.sources[0].result.as_ref().unwrap().entries;
        assert_eq!(entries.len(), 1);
        let preview = entries[0].previews.iter().find(|p| p.line == 5).unwrap();
        let raw = preview.preview.get();
        let (before_surrogate, last_unit) = raw.split_at(raw.len() - 7);
        assert!(last_unit.eq_ignore_ascii_case("\\ud83d\""));
        let decoded_prefix: String =
            serde_json::from_str(&format!("{before_surrogate}\"")).unwrap();
        assert_eq!(decoded_prefix, prefix);
    }
}

#[path = "multi_source_read_routing.rs"]
mod read_routing;

#[path = "multi_source_write_selection.rs"]
mod write_selection;
