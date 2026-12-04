use super::{ascii_json, companion::session_proof, decode};
use crate::resource_records::eagle::tests::loopback;
use std::{
    io::{self, Read, Write},
    net::TcpStream,
};

const RECEIPT: &str = r#"{"success":true,"data":[{"success":true,"itemId":"A"}]}"#;

pub(super) fn respond_to_challenge(socket: &mut TcpStream, token: &str, trusted: bool) {
    let nonce = loopback::proof_challenge(socket);
    let mut proof = session_proof(token, socket.local_addr().unwrap().port(), &nonce);
    if !trusted {
        // Change a digest digit while keeping the expected response framing.
        proof.replace_range(..1, if proof.starts_with('0') { "1" } else { "0" });
    }
    write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 64\r\nConnection: keep-alive\r\n\r\n{proof}").unwrap();
}

#[test]
fn companion_session_proof_matches_independent_hmac_vector() {
    let token = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaA";
    let nonce = "01".repeat(32);
    // Generated separately with Node's crypto.createHmac.
    assert_eq!(
        session_proof(token, 41597, &nonce),
        "8b615b214ed1d3e142ddd06d394b067ec7c304a19479a9238c26b7c3ef44d47d"
    );
}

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
