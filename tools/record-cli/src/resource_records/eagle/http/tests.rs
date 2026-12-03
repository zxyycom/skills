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
