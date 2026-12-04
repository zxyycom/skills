use super::super::tests::respond_to_challenge;
use super::*;
use crate::resource_records::eagle::tests::loopback;
use std::{
    cell::Cell,
    io::Write,
    net::{Ipv4Addr, TcpListener},
    path::PathBuf,
    rc::Rc,
    sync::mpsc::{Receiver, channel},
    thread::{self, JoinHandle},
    time::Duration,
};

const TOKEN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaA";
const FILE: &str = "attachment; filename*=UTF-8''%E5%8E%9F%E4%BB%B6%20%F0%9F%92%A1.png";

fn target() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\nonexistent-fixture.library")
    } else {
        PathBuf::from("/nonexistent-fixture.library")
    }
}

struct Server {
    port: u16,
    arrived: Receiver<()>,
    server: JoinHandle<()>,
}

impl Server {
    fn start(response_head: String, body: &[u8]) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, arrived) = channel();
        let body = body.to_vec();
        let server = thread::spawn(move || {
            let mut stream = loopback::accept(&listener);
            respond_to_challenge(&mut stream, TOKEN, true);
            let (headers, body_value) =
                loopback::post(&mut stream, "/v1/original").expect("original request");
            let host = format!("127.0.0.1:{port}");
            let bearer = format!("Bearer {TOKEN}");
            assert_eq!(loopback::header(&headers, "Host"), Some(host.as_str()));
            assert_eq!(
                loopback::header(&headers, "Authorization"),
                Some(bearer.as_str())
            );
            assert_eq!(loopback::header(&headers, "Origin"), None);
            assert_eq!(
                body_value,
                json!({"libraryPath":target(),"itemId":"ITEM-1"})
            );
            tx.send(()).unwrap();
            stream.write_all(response_head.as_bytes()).unwrap();
            let _ = stream.write_all(&body);
        });
        Self {
            port,
            arrived,
            server,
        }
    }

    fn open(&self, generation: Rc<Cell<u32>>) -> Result<Original, String> {
        let port = self.port;
        open_with(
            &target(),
            "ITEM-1",
            Box::new(move || fixture_settings(port, generation.get())),
        )
    }

    fn finish(self) {
        self.arrived.recv_timeout(Duration::from_secs(4)).unwrap();
        self.server.join().unwrap();
    }
}

fn fixture_settings(port: u16, generation: u32) -> Result<Settings, String> {
    Settings::parse(json!({"port":port,"session":{"id":format!("00000000-0000-4000-8000-{generation:012x}"),"token":TOKEN,"libraryPath":target(),"mode":"read"}}).to_string().as_bytes())
}

fn response(length: u64, disposition: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {length}\r\nContent-Disposition: {disposition}\r\nConnection: close\r\n\r\n"
    )
}

#[test]
fn posts_only_bound_identity_and_streams_utf8_basename_and_exact_bytes() {
    for body in [b"abc" as &[u8], b""] {
        let server = Server::start(response(body.len() as u64, FILE), body);
        let mut original = server.open(Default::default()).unwrap();
        assert_eq!(original.basename, "原件 💡.png");
        assert_eq!(original.length, body.len() as u64);
        let mut bytes = Vec::new();
        original.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, body);
        server.finish();
    }
}

#[test]
fn truncated_overlong_and_revoked_originals_never_reach_verified_eof() {
    for (length, body, generation, message) in [
        (4, b"abc" as &[u8], 0, "truncated"),
        (2, b"abc", 0, "Content-Length"),
        (0, b"", 1, "session changed"),
    ] {
        let state = Rc::new(Cell::new(0));
        let server = Server::start(response(length, FILE), body);
        let mut original = server.open(state.clone()).unwrap();
        state.set(generation);
        let error = original.read_to_end(&mut Vec::new()).unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
        assert!(original.read(&mut [0]).is_err());
        server.finish();
    }
}

#[test]
fn malformed_original_headers_are_refused() {
    for head in [
        response(0, "attachment; filename*=UTF-8''%2E%2E%2Foutside"),
        response(0, "attachment; filename*=UTF-8''%FF"),
        response(0, "attachment; filename*=UTF-8''CON.txt"),
        response(0, FILE).replace(
            "Content-Length: 0",
            "Content-Length: 0\r\ncontent-length: 0",
        ),
        response(0, FILE).replace("Content-Length: 0", "Transfer-Encoding: chunked"),
        response(0, FILE).replace("application/octet-stream", "application/json"),
        response(0, FILE).replace("Connection: close", "Content-Encoding: gzip"),
    ] {
        let line = head.strip_suffix("\r\n").unwrap();
        assert!(
            framing::companion_head(line.as_bytes(), "content-disposition")
                .and_then(headers::original_headers)
                .is_err(),
            "{head:?}"
        );
    }
}

#[test]
fn original_rejection_reports_bounded_sanitized_diagnostic() {
    let diagnostic = format!(
        r#"{{"status":"rejected","diagnostic":{{"stage":"original-open","code":"ENOENT","message":"Missing 原件.png\u0007 Bearer {TOKEN}"}}}}"#
    );
    let wire = format!(
        "HTTP/1.1 500 Fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        diagnostic.len()
    );
    let server = Server::start(wire, diagnostic.as_bytes());
    let error = server.open(Default::default()).unwrap_err();
    assert!(
        error.contains("original-open [ENOENT]: Missing 原件.png"),
        "{error}"
    );
    assert!(!error.contains(TOKEN) && !error.contains('\u{7}'));
    server.finish();

    let oversized = framing::companion_head(
        b"HTTP/1.1 404 Fixture\r\nContent-Type: application/json\r\nContent-Length: 4097\r\n",
        "content-disposition",
    )
    .unwrap();
    let detail = read_rejection(io::empty(), &oversized, TOKEN);
    assert!(
        detail.contains("invalid companion diagnostic Content-Length"),
        "{detail}"
    );
}

#[test]
fn settings_bind_only_to_the_authorized_library_and_validate_port_fields() {
    let settings = fixture_settings(1, 1).unwrap();
    assert!(
        settings
            .bound_session(&target().with_file_name("other.library"))
            .is_err()
    );
    let primary = target().with_file_name("K.library");
    let collision = primary.with_file_name("K.library");
    let snapshot = Settings::parse(
        json!({"port":1,"session":{
            "id":"00000000-0000-4000-8000-000000000001","token":TOKEN,
            "libraryPath":primary,"mode":"read"
        }})
        .to_string()
        .as_bytes(),
    )
    .unwrap();
    assert!(snapshot.bound_session(&primary).is_ok());
    assert!(snapshot.bound_session(&collision).is_err());
    #[cfg(windows)]
    assert!(snapshot.bound_session(Path::new("c:/K.library")).is_ok());
    assert!(Settings::parse(br#"{"port":123}"#).is_err());
    assert!(Settings::parse(br#"{"port":0,"session":null}"#).is_err());
    assert!(Settings::parse(br#"{"port":123,"session":null,"token":"invalid"}"#).is_err());
    for preference in [json!("auto"), json!(123)] {
        let bytes = json!({"port":456,"session":null,"portPreference":preference}).to_string();
        assert_eq!(
            Settings::parse(bytes.as_bytes()).unwrap().address().port(),
            456
        );
    }
    for preference in [json!(0), json!(65536), json!("fixed")] {
        let bytes = json!({"port":123,"session":null,"portPreference":preference}).to_string();
        assert!(Settings::parse(bytes.as_bytes()).is_err());
    }
}
