use super::super::tests::respond_to_challenge;
use super::*;
use crate::resource_records::eagle::http::settings::Settings;
use crate::resource_records::eagle::tests::loopback;
use std::{
    cell::Cell,
    io::Write,
    net::{Ipv4Addr, TcpListener},
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
};

const TOKEN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaA";

fn root() -> PathBuf {
    if cfg!(windows) {
        r"C:\fixture"
    } else {
        "/fixture"
    }
    .into()
}

fn snapshot(port: u16, generation: u32, mode: &str) -> Result<Settings, String> {
    Settings::parse(
        json!({"port":port,"session":{
            "id":format!("00000000-0000-4000-8000-{generation:012x}"),
            "token":TOKEN,"libraryPath":root().join("target.library"),"mode":mode
        }})
        .to_string()
        .as_bytes(),
    )
}

fn offer(
    port: u16,
    generation: impl Fn(usize) -> u32 + 'static,
    mode: &'static str,
    hash: Option<&str>,
) -> ReplaceOutcome {
    let reads = Cell::new(0);
    send_with(
        ReplaceRequest {
            library: &root().join("target.library"),
            item_id: "FIXED",
            source: &root().join("原件 ✨.json"),
            expected_sha256: hash,
        },
        Box::new(move || {
            let count = reads.get();
            reads.set(count + 1);
            snapshot(port, generation(count), mode)
        }),
    )
}

fn frame(status: u16, body: &str) -> String {
    format!(
        "HTTP/1.1 {status} Fixture\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

struct Server {
    port: u16,
    received: Receiver<serde_json::Value>,
    thread: JoinHandle<TcpListener>,
}

fn serve(reply: Option<String>) -> Server {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let (send, received): (Sender<_>, _) = mpsc::channel();
    let thread = thread::spawn(move || {
        let mut stream = loopback::accept(&listener);
        respond_to_challenge(&mut stream, TOKEN, true);
        let Some((headers, payload)) = loopback::post(&mut stream, "/v2/replace") else {
            assert!(reply.is_none(), "expected a POST, not EOF");
            return listener;
        };
        let host = format!("127.0.0.1:{port}");
        let bearer = format!("Bearer {TOKEN}");
        assert_eq!(loopback::header(&headers, "Host"), Some(host.as_str()));
        assert_eq!(
            loopback::header(&headers, "Authorization"),
            Some(bearer.as_str())
        );
        assert_eq!(loopback::header(&headers, "Origin"), None);
        send.send(payload).unwrap();
        if let Some(reply) = reply {
            stream.write_all(reply.as_bytes()).unwrap();
        }
        listener
    });
    Server {
        port,
        received,
        thread,
    }
}

#[test]
fn wrong_companion_proof_receives_no_replacement_request() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let peer = thread::spawn(move || {
        let mut stream = loopback::accept(&listener);
        respond_to_challenge(&mut stream, TOKEN, false);
        assert_eq!(
            stream.read(&mut [0_u8; 1]).unwrap(),
            0,
            "request sent to wrong listener"
        );
        listener
    });
    let outcome = offer(port, |_| 1, "read-write", None);
    let listener = peer.join().unwrap();
    assert_no_second_connection(&listener);
    assert!(
        matches!(outcome, ReplaceOutcome::NotInvoked(detail) if detail.contains("invalid session proof"))
    );
}

fn assert_no_second_connection(listener: &TcpListener) {
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock,
        "replacement opened a second connection"
    );
}

impl Server {
    // Observe after the client returns, not before it has classified the reply.
    fn finish(self) -> Receiver<serde_json::Value> {
        let listener = self.thread.join().unwrap();
        assert_no_second_connection(&listener);
        self.received
    }
}

#[test]
fn read_only_and_pre_send_revocation_are_not_invoked_without_request_bytes() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    assert!(
        matches!(offer(listener.local_addr().unwrap().port(), |_| 1, "read", None), ReplaceOutcome::NotInvoked(detail) if detail.contains("read-only"))
    );
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    let server = serve(None);
    assert!(
        matches!(offer(server.port, |count| count as u32, "read-write", None), ReplaceOutcome::NotInvoked(detail) if detail.contains("before send"))
    );
    assert!(server.finish().try_recv().is_err());
}

#[test]
fn unsafe_replacement_inputs_are_rejected_before_connect() {
    let target = root().join("target.library");
    let outside = root().join("source.json");
    let inside = target.join("source.json");
    // Only serialize the path; never create or open it.
    let oversize = root().join("a".repeat(64 * 1024));
    for (item_id, source, expected, diagnostic) in [
        (
            "invalid/path",
            &outside,
            None,
            "invalid replacement item ID",
        ),
        ("FIXED", &outside, Some("bad-hash"), "expected SHA-256"),
        (
            "FIXED",
            &PathBuf::from("relative.json"),
            None,
            "invalid replacement source",
        ),
        ("FIXED", &inside, None, "inside the bound library"),
        ("FIXED", &oversize, None, "request exceeds 64 KiB"),
    ] {
        let outcome = send_with(
            ReplaceRequest {
                library: &target,
                item_id,
                source,
                expected_sha256: expected,
            },
            Box::new(|| panic!("unsafe offer must not even load settings")),
        );
        assert!(
            matches!(outcome, ReplaceOutcome::NotInvoked(detail) if detail.contains(diagnostic))
        );
    }
}

#[test]
fn stable_wire_receipts_classify_one_exact_post_and_omit_absent_digest() {
    let server = serve(Some(frame(202, r#"{"status":"submitted"}"#)));
    assert!(matches!(
        offer(server.port, |_| 1, "read-write", None),
        ReplaceOutcome::Submitted
    ));
    assert_eq!(
        server.finish().try_recv().unwrap(),
        json!({"libraryPath":root().join("target.library"), "sourcePath":root().join("原件 ✨.json"), "itemId":"FIXED"})
    );
}

#[test]
fn receipt_diagnostics_preserve_the_sdk_boundary() {
    for (status, body, kind) in [
        (
            404,
            r#"{"status":"rejected"}"#,
            "does not support submit-only",
        ),
        (409, r#"{"status":"not_invoked","reason":"busy"}"#, "busy"),
        (
            500,
            r#"{"status":"not_invoked","diagnostic":{"stage":"replace-source","code":"EACCES","message":"Unable to open source.json"}}"#,
            "replace-source [EACCES]: Unable to open source.json",
        ),
        (
            502,
            r#"{"status":"unknown","diagnostic":{"stage":"replace-sdk","code":"EIO","message":"Eagle write interrupted"}}"#,
            "replace-sdk [EIO]: Eagle write interrupted",
        ),
    ] {
        let receipt = frame(status, body);
        let outcome = read_receipt(receipt.as_bytes(), TOKEN).unwrap();
        match (status, outcome) {
            (404 | 409 | 500, ReplaceOutcome::NotInvoked(detail))
            | (502, ReplaceOutcome::Unknown(detail)) => {
                assert!(detail.contains(kind), "{detail}")
            }
            _ => panic!("unexpected outcome for HTTP {status}; expected {kind}"),
        }
    }
}

#[test]
fn invalid_receipts_are_rejected_at_the_decoding_boundary() {
    let valid = frame(202, r#"{"status":"submitted"}"#);
    for reply in [
        format!("{valid}extra"),
        valid[..valid.len() - 1].to_owned(),
        valid.replace("application/json", "text/plain"),
        valid.replace(
            "Connection: close",
            "Content-Length: 20\r\nConnection: close",
        ),
        frame(200, r#"{"status":"submitted"}"#),
        frame(200, r#"{"status":"applied"}"#),
        frame(202, r#"{"status":"applied"}"#),
        valid.replace(" 202 ", " +202 "),
        frame(202, r#"{"status":"submitted","status":"submitted"}"#),
        frame(202, r#"{"status":"submitted","extra":true}"#),
        frame(409, r#"{"status":"not_invoked","reason":null}"#),
        frame(500, r#"{"status":"not_invoked"}"#),
        frame(
            500,
            r#"{"status":"not_invoked","diagnostic":{"stage":"replace-sdk","message":"Entered SDK"}}"#,
        ),
    ] {
        assert!(read_receipt(reply.as_bytes(), TOKEN).is_err(), "{reply:?}");
    }
}

#[test]
fn uncertain_or_unframed_outcomes_never_confirm_or_authorize_retry() {
    for (reply, revoke) in [
        (None, false),
        (Some(frame(202, r#"{"status":"submitted"}"#)), true),
    ] {
        let server = serve(reply);
        let digest = "a".repeat(64);
        assert!(matches!(
            offer(
                server.port,
                move |count| if revoke && count >= 2 { 2 } else { 1 },
                "read-write",
                Some(&digest)
            ),
            ReplaceOutcome::Unknown(_)
        ));
        assert_eq!(
            server.finish().try_recv().unwrap()["expectedSha256"],
            digest
        );
    }
}
