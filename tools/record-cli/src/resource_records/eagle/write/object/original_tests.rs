//! Import/reuse reads the original HTTP bytes, never the metadata path.

use super::*;
use crate::resource_records::eagle::http::{CallError, Original, Tool, fixture_original};
use crate::resource_records::eagle::tests::loopback;
use std::{
    cell::Cell,
    io::Write,
    net::{Ipv4Addr, TcpListener},
    rc::Rc,
};

const ITEM: &str = "IMPORTED-1";
const BYTES: &[u8] = b"\x00\xffsynthetic original";

struct Metadata {
    path: PathBuf,
    item: Value,
    port: u16,
    imports: Rc<Cell<u32>>,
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
            Tool::Add => {
                self.imports.set(self.imports.get() + 1);
                assert_eq!(params["items"][0]["annotation"], self.item["annotation"]);
                assert_eq!(params["items"][0]["tags"], self.item["tags"]);
                Ok(json!([{"success":true,"itemId":ITEM}]))
            }
            _ => panic!("unexpected tool: {tool:?}"),
        }
    }

    fn original(&self, library: &Path, id: &str) -> Result<Original, String> {
        assert_eq!(library, self.path);
        assert_eq!(id, ITEM);
        fixture_original(library, id, self.port)
    }
}

enum Action {
    Import,
    Resume,
}

impl Action {
    fn invoke(self, eagle: &Eagle, reg: &Registration) -> (Result<String, String>, u32) {
        match self {
            Action::Import => (eagle.import_local_object(reg), 1),
            Action::Resume => (
                eagle
                    .reusable_object(reg, &[], true)
                    .map_err(|error| match error {
                        PrepareError::Unknown(message) => message,
                        _ => panic!("pending result must not authorize a retry"),
                    })
                    .map(|id| id.expect("fixture returned a tagged candidate")),
                0,
            ),
        }
    }
}

fn note_and_source(directory: &Path, name_in_note: Option<&str>) -> (Registration, ObjectNote) {
    let source = directory.join("original.png");
    fs::write(&source, BYTES).unwrap();
    let reg = Registration {
        reference: "Asset@v1".into(),
        key: "fixture-registration".into(),
        sha256: sha(BYTES),
        source,
        filename: "original.png".into(),
        fresh: true,
        reuse: None,
        request_hash: None,
    };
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
    (reg, note)
}

fn check(
    action: Action,
    name_in_note: Option<&str>,
    stream_name: &str,
    stream_bytes: &[u8],
    stage_inside_library: bool,
) -> Result<String, String> {
    let tmp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let library = root.join("fixture.library");
    fs::create_dir(&library).unwrap();
    let (reg, note) = note_and_source(
        if stage_inside_library {
            &library
        } else {
            &root
        },
        name_in_note,
    );
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let imports = Rc::new(Cell::new(0));
    let metadata = Metadata {
        path: library_binding(&library).unwrap(),
        item: json!({"id":ITEM,"isDeleted":false,"tags":[OBJECT_TAG,registration_tag(&reg)],
            "filePath":"file:///never-open-this-fixture-path",
            "annotation":serde_json::to_string(&note).unwrap()}),
        port: listener.local_addr().unwrap().port(),
        imports: imports.clone(),
    };
    let binding = metadata.path.clone();
    let eagle = Eagle::with_transport(&library, "fixture", Box::new(metadata)).unwrap();
    if stage_inside_library {
        let error = eagle.import_local_object(&reg).unwrap_err();
        assert_eq!(imports.get(), 0);
        listener.set_nonblocking(true).unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        return Err(error);
    }
    thread::scope(|scope| {
        let server = scope.spawn(move || {
            let mut socket = loopback::accept(&listener);
            let (_, body) = loopback::post(&mut socket, "/v1/original").expect("original request");
            assert_eq!(body, json!({"itemId":ITEM,"libraryPath":binding}));
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nContent-Disposition: attachment; filename*=UTF-8''{stream_name}\r\nConnection: close\r\n\r\n", stream_bytes.len()).unwrap();
            socket.write_all(stream_bytes).unwrap();
        });
        let (result, expected_imports) = action.invoke(&eagle, &reg);
        server.join().unwrap();
        assert_eq!(imports.get(), expected_imports);
        result
    })
}

#[test]
fn synthetic_import_confirms_stream_hash_and_trusted_name_and_refuses_internal_source() {
    assert_eq!(
        check(
            Action::Import,
            Some("original.png"),
            "renamed.png",
            BYTES,
            false
        )
        .unwrap(),
        ITEM
    );
    assert!(
        check(
            Action::Import,
            Some("original.png"),
            "original.png",
            b"changed",
            false
        )
        .unwrap_err()
        .contains("WRITE_UNVERIFIED")
    );
    assert!(
        check(
            Action::Import,
            Some("original.png"),
            "original.png",
            BYTES,
            true
        )
        .unwrap_err()
        .contains("outside the bound library")
    );
}

#[test]
fn pending_reuse_checks_filename_and_complete_hash_without_reimporting() {
    assert_eq!(
        check(
            Action::Resume,
            Some("original.png"),
            "renamed.png",
            BYTES,
            false
        )
        .unwrap(),
        ITEM
    );
    assert_eq!(
        check(Action::Resume, None, "original.png", BYTES, false).unwrap(),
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
        let error = check(Action::Resume, name, basename, bytes, false).unwrap_err();
        assert!(
            error.contains(message) && error.contains("do not reimport"),
            "{error}"
        );
    }
}
