//! Keep library-local sources out of imports and verify unresolved originals independently.

use super::*;
use crate::resource_records::eagle::http::{CallError, Original, Tool};
use std::io::Cursor;

const ITEM: &str = "IMPORTED-1";
const BYTES: &[u8] = b"\x00\xffsynthetic original";

struct Metadata {
    path: PathBuf,
    item: Value,
    basename: String,
    bytes: Vec<u8>,
}

impl Transport for Metadata {
    fn call(&self, tool: Tool, params: Value) -> Result<Value, CallError> {
        match tool {
            Tool::AppInfo => Ok(json!({"libraryPath":self.path})),
            Tool::Get => {
                assert!(
                    params["ids"] == json!([ITEM]) || params["tags"][0] == self.item["tags"][1]
                );
                Ok(json!([self.item]))
            }
            _ => panic!("unexpected tool: {tool:?}"),
        }
    }

    fn original(&self, library: &Path, id: &str) -> Result<Original, String> {
        assert_eq!(library, self.path);
        assert_eq!(id, ITEM);
        Ok(Original::fixture(
            self.basename.clone(),
            self.bytes.len() as u64,
            Cursor::new(self.bytes.clone()),
        ))
    }
}

fn registration(source: PathBuf) -> Registration {
    Registration {
        reference: "Asset@v1".into(),
        key: "fixture-registration".into(),
        sha256: sha(BYTES),
        source,
        filename: "original.png".into(),
        fresh: true,
        reuse: None,
        request_hash: None,
    }
}

fn check_pending_reuse(
    library: &Path,
    name_in_note: Option<&str>,
    stream_name: &str,
    stream_bytes: &[u8],
) -> Result<String, String> {
    let reg = registration(library.with_file_name("original.png"));
    let note = ObjectNote {
        format: OBJECT_TAG.into(),
        library_id: "fixture".into(),
        key: reg.key.clone(),
        reference: storage_ref(&reg.reference),
        sha256: reg.sha256.clone(),
        filename: name_in_note.map(str::to_owned),
        request_hash: None,
        versions: None,
    };
    let metadata = Metadata {
        path: library_binding(library).unwrap(),
        item: json!({"id":ITEM,"isDeleted":false,"tags":[OBJECT_TAG,registration_tag(&reg)],
            "filePath":"file:///never-open-this-fixture-path",
            "annotation":serde_json::to_string(&note).unwrap()}),
        basename: stream_name.into(),
        bytes: stream_bytes.to_owned(),
    };
    let eagle = Eagle::with_transport(library, "fixture", Box::new(metadata)).unwrap();
    eagle
        .reusable_object(&reg, &[], true)
        .map_err(|error| match error {
            PrepareError::Unknown(message) => message,
            _ => panic!("pending result must not authorize a retry"),
        })
        .map(|id| id.expect("fixture returned a tagged candidate"))
}

#[test]
fn native_import_refuses_internal_source_before_contacting_eagle() {
    struct NoTransport;

    impl Transport for NoTransport {
        fn call(&self, tool: Tool, _params: Value) -> Result<Value, CallError> {
            panic!("internal source must not call {tool:?}");
        }

        fn original(&self, _library: &Path, _id: &str) -> Result<Original, String> {
            panic!("internal source must not read an original");
        }
    }

    let tmp = tempfile::tempdir().unwrap();
    let library = fs::canonicalize(tmp.path())
        .unwrap()
        .join("fixture.library");
    fs::create_dir(&library).unwrap();
    let reg = registration(library.join("original.png"));
    fs::write(&reg.source, BYTES).unwrap();
    let eagle = Eagle::build(&library, "fixture", Box::new(NoTransport)).unwrap();
    assert!(
        eagle
            .import_local_object(&reg)
            .is_err_and(|error| matches!(error, AddError::NotSent(detail) if detail.contains("outside the bound library")))
    );
}

#[test]
fn pending_reuse_checks_filename_and_complete_hash_without_reimporting() {
    let tmp = tempfile::tempdir().unwrap();
    let library = fs::canonicalize(tmp.path())
        .unwrap()
        .join("fixture.library");
    assert_eq!(
        check_pending_reuse(&library, Some("original.png"), "renamed.png", BYTES).unwrap(),
        ITEM
    );
    assert_eq!(
        check_pending_reuse(&library, None, "original.png", BYTES).unwrap(),
        ITEM
    );
    for (name, basename, bytes, message) in [
        (None, "renamed.png", BYTES, "NAME_MISMATCH"),
        (
            Some("different.png"),
            "original.png",
            BYTES,
            "NAME_MISMATCH",
        ),
        (
            Some("original.png"),
            "original.png",
            b"changed",
            "FINGERPRINT_MISMATCH",
        ),
    ] {
        let error = check_pending_reuse(&library, name, basename, bytes).unwrap_err();
        assert!(
            error.contains(message) && error.contains("do not reimport"),
            "{error}"
        );
    }
}
