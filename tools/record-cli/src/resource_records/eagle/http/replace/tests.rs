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
        let Some((headers, payload)) = loopback::post(&mut stream, "/v1/replace") else {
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

impl Server {
    // Observe after the client returns, not before it has classified the reply.
    fn finish(self) -> Receiver<serde_json::Value> {
        let listener = self.thread.join().unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock,
            "replacement was retried"
        );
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
    for (status, body, hash, kind) in [
        (200, r#"{"status":"applied"}"#, None, "applied"),
        (
            409,
            r#"{"status":"not_invoked","reason":"busy"}"#,
            Some("a".repeat(64)),
            "busy",
        ),
        (
            409,
            r#"{"status":"not_invoked"}"#,
            Some("c".repeat(64)),
            "not_invoked",
        ),
        (502, r#"{"status":"unknown"}"#, None, "unknown"),
    ] {
        let server = serve(Some(frame(status, body)));
        let outcome = offer(server.port, |_| 1, "read-write", hash.as_deref());
        assert_eq!(
            kind,
            match outcome {
                ReplaceOutcome::Applied => "applied",
                ReplaceOutcome::NotInvoked(detail) if detail.contains("busy") => "busy",
                ReplaceOutcome::NotInvoked(_) => "not_invoked",
                ReplaceOutcome::Unknown(detail) if detail.contains("SDK outcome unknown") =>
                    "unknown",
                ReplaceOutcome::Unknown(detail) => panic!("unexpected detail: {detail}"),
            }
        );
        let mut expected = json!({"libraryPath":root().join("target.library"), "sourcePath":root().join("原件 ✨.json"), "itemId":"FIXED"});
        if let Some(hash) = hash {
            expected["expectedSha256"] = json!(hash);
        }
        assert_eq!(server.finish().try_recv().unwrap(), expected);
    }
}

#[test]
fn uncertain_or_unframed_outcomes_never_confirm_or_authorize_retry() {
    let valid = frame(200, r#"{"status":"applied"}"#);
    let rejection = frame(409, r#"{"status":"not_invoked"}"#);
    // Exercise malformed receipts at their framing boundary. One malformed wire
    // reply below checks the separate mapping to an unknown send outcome.
    for reply in [
        format!("{valid}extra"),
        valid[..valid.len() - 1].to_owned(),
        valid.replace("application/json", "text/plain"),
        valid.replace(
            "Connection: close",
            "Content-Length: 20\r\nConnection: close",
        ),
        frame(302, r#"{"status":"applied"}"#),
        valid.replace(" 200 ", " +200 "),
        frame(200, r#"{"status":"applied","status":"applied"}"#),
        frame(200, r#"{"status":"applied","extra":true}"#),
        frame(409, r#"{"status":"not_invoked","reason":null}"#),
        frame(500, r#"{"status":"not_invoked"}"#),
    ] {
        assert!(read_receipt(reply.as_bytes()).is_err(), "{reply:?}");
    }
    for (reply, revoke) in [
        (None, false),
        (Some(rejection), true),
        (Some(valid.clone()), true),
        (Some(format!("{valid}extra")), false),
    ] {
        let server = serve(reply);
        assert!(matches!(
            offer(
                server.port,
                move |count| if revoke && count >= 2 { 2 } else { 1 },
                "read-write",
                None
            ),
            ReplaceOutcome::Unknown(_)
        ));
        assert_eq!(server.finish().try_recv().unwrap()["itemId"], "FIXED");
    }
}
