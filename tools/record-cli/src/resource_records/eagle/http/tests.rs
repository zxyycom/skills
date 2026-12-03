use super::{ascii_json, decode};
use std::io::{self, Read};

const RECEIPT: &str = r#"{"success":true,"data":[{"success":true,"itemId":"A"}]}"#;

#[test]
fn decodes_close_framing_and_refuses_incomplete_success_receipts() {
    let close_delimited = format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{RECEIPT}");
    assert_eq!(
        decode(close_delimited.as_bytes()).unwrap()[0]["itemId"],
        "A"
    );
    let truncated = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{RECEIPT}",
        RECEIPT.len() + 1
    );
    let error = decode(truncated.as_bytes()).unwrap_err();
    assert!(error.contains("incomplete HTTP body"), "{error}");
}

#[test]
fn replacement_http_uses_private_loopback_and_classifies_only_complete_json_receipts() {
    use super::{Tool, wire_request};
    for (reply, kind) in [
        (
            "HTTP/1.1 200 OK\r\nContent-Length: 21\r\n\r\n{\"status\":\"replaced\"}",
            "unknown",
        ),
        (
            "HTTP/1.1 202 OK\r\nContent-Length: 24\r\n\r\n{\"status\":\"unconfirmed\"}",
            "unknown",
        ),
        (
            "HTTP/1.1 400 Bad\r\nContent-Length: 2\r\n\r\n{}",
            "rejected",
        ),
        ("HTTP/1.1 400 Bad\r\nContent-Length: 3\r\n\r\n{}", "unknown"),
        ("HTTP/1.1 500 Bad\r\nContent-Length: 2\r\n\r\n{}", "unknown"),
        ("HTTP/1.1 400 Bad\r\nConnection: close\r\n\r\n{}", "unknown"),
    ] {
        assert_replacement_receipt(reply, kind);
    }
    for tool in [Tool::AppInfo, Tool::WebLibrary] {
        assert!(
            wire_request(tool, serde_json::json!({}))
                .unwrap()
                .authorization
                .is_none()
        );
    }
}

fn assert_replacement_receipt(reply: &'static str, kind: &str) {
    use super::{FileReplacement, Replacement, replace_file};
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = reply_to_request(listener, reply);
    let result = replace_file(FileReplacement {
        address: addr,
        token: &"x".repeat(32),
        library: r"C:\library",
        id: "ID",
        source: r"C:\new.json",
        prior: &"a".repeat(64),
    });
    assert!(match kind {
        "rejected" => matches!(result, Replacement::Rejected),
        _ => matches!(result, Replacement::Unconfirmed),
    });
    let request = server.join().unwrap();
    let text = String::from_utf8(request).unwrap();
    assert!(text.starts_with("POST /replace-file HTTP/1.0\r\n"));
    assert!(text.contains(&format!("Authorization: Bearer {}\r\n", "x".repeat(32))));
    let body: serde_json::Value =
        serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"library":r"C:\library","itemId":"ID","filePath":r"C:\new.json","expectedSha256":"a".repeat(64)})
    );
}

struct OpenAfterFrame;

impl Read for OpenAfterFrame {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::WouldBlock))
    }
}

#[test]
fn complete_length_delimited_receipt_does_not_wait_for_eof() {
    let response = format!(
        "HTTP/1.1 200 OK\r\nConnection: keep-alive\r\nContent-Length: {}\r\n\r\n{RECEIPT}",
        RECEIPT.len()
    );
    // The peer has sent every declared byte but is not closing. Any attempt
    // to read again would block; no wall-clock timing or real plugin needed.
    let reader = response.as_bytes().chain(OpenAfterFrame);
    assert_eq!(decode(reader).unwrap()[0]["itemId"], "A");
}

#[test]
fn request_ascii_json_round_trips_unicode_source_paths() {
    let unicode = serde_json::json!({"path":"字形🎨.png"});
    let wire = ascii_json(&unicode.to_string());
    assert!(wire.is_ascii());
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&wire).unwrap(),
        unicode
    );
}

fn reply_to_request(
    listener: std::net::TcpListener,
    reply: &'static str,
) -> std::thread::JoinHandle<Vec<u8>> {
    use std::io::{Read, Write};
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut bytes = Vec::new();
        let mut chunk = [0; 4096];
        loop {
            let n = stream.read(&mut chunk).unwrap();
            assert!(n > 0);
            bytes.extend_from_slice(&chunk[..n]);
            if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                let headers = String::from_utf8_lossy(&bytes[..end]);
                let length: usize = headers
                    .lines()
                    .find_map(|line| line.strip_prefix("Content-Length: "))
                    .unwrap()
                    .parse()
                    .unwrap();
                if bytes.len() >= end + 4 + length {
                    break;
                }
            }
        }
        stream.write_all(reply.as_bytes()).unwrap();
        bytes
    })
}
