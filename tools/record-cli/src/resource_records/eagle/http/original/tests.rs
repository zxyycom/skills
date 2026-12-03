use super::*;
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
    fn start(headers: String, body: &'static [u8]) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, arrived) = channel();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let request = String::from_utf8(
                crate::resource_records::eagle::http::framing::read_header(&mut reader).unwrap(),
            )
            .unwrap();
            assert!(request.starts_with("POST /v1/original HTTP/1.0\r\n"));
            assert!(request.contains(&format!("\r\nHost: 127.0.0.1:{port}\r\n")));
            assert!(request.contains(&format!("\r\nAuthorization: Bearer {TOKEN}\r\n")));
            assert!(!request.contains("Origin:"));
            let length: usize = request
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length: "))
                .unwrap()
                .parse()
                .unwrap();
            let mut bytes = vec![0; length];
            reader.read_exact(&mut bytes).unwrap();
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&bytes).unwrap(),
                json!({"libraryPath":target(),"itemId":"ITEM-1"})
            );
            tx.send(()).unwrap();
            stream.write_all(headers.as_bytes()).unwrap();
            let _ = stream.write_all(body);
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
    let server = Server::start(response(3, FILE), b"abc");
    let mut original = server.open(Default::default()).unwrap();
    assert_eq!(original.basename, "原件 💡.png");
    let mut bytes = Vec::new();
    original.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"abc");
    server.finish();
}

#[test]
fn truncated_overlong_and_revoked_originals_never_reach_verified_eof() {
    for (length, body, generation, message) in [
        (4, b"abc" as &[u8], 0, "truncated"),
        (2, b"abc", 0, "Content-Length"),
        (3, b"abc", 2, "session changed"),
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
fn malformed_headers_wrong_library_and_unknown_settings_are_refused() {
    for head in [
        response(0, "attachment; filename*=UTF-8''%2E%2E%2Foutside"),
        response(0, "attachment; filename*=UTF-8''%FF"),
        response(0, "attachment; filename*=UTF-8''CON.txt"),
        response(0, FILE).replace(
            "Content-Length: 0",
            "Content-Length: 0\r\ncontent-length: 0",
        ),
        response(0, FILE).replace("Content-Length: 0", "Transfer-Encoding: chunked"),
        response(0, FILE).replace("200 OK", "302 Found"),
    ] {
        let server = Server::start(head, b"");
        assert!(server.open(Default::default()).is_err());
        server.finish();
    }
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
}
