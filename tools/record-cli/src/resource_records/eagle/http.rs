//! Loopback HTTP: existing V4 tools for originals, built-in Web API v2 for card displays.

mod framing;
use framing::read_response;

use super::{Eagle, valid_item_id};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::Path,
    time::{Duration, Instant},
};

const ADDRESS: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 41596);
const WEB_ADDRESS: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 41595);
// One deadline per tool call (connect, request, response), never a write retry.
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug)]
pub(super) enum Tool {
    AppInfo,
    Get,
    Add,
    WebLibrary,
    WebCard,
    WebUpdate,
}

impl Tool {
    fn name(self) -> &'static str {
        match self {
            Self::AppInfo => "get_app_info",
            Self::Get => "item_get",
            Self::Add => "item_add",
            Self::WebLibrary => "/api/v2/library/info",
            Self::WebCard => "/api/v2/item/get",
            Self::WebUpdate => "/api/v2/item/update",
        }
    }
}

// This is an adapter hook for the Plugin SDK, not an HTTP tool.
// Rejected means the invocation has finished with an explicit failure.
pub(super) enum Replacement {
    Submitted(super::service::Pending),
    Rejected,
    NotInvoked,
    Unconfirmed,
}

pub(super) struct IndexReplacement<'a> {
    pub(super) library: &'a Path,
    pub(super) id: &'a str,
    pub(super) prior: &'a str,
    pub(super) next: &'a str,
    pub(super) seed: Option<&'a str>,
    pub(super) source: &'a Path,
}

pub(super) trait Transport {
    fn can_replace_index(&self) -> bool {
        false
    }

    fn replace_index(&self, _request: IndexReplacement<'_>) -> Replacement {
        Replacement::Unconfirmed
    }

    fn call(&self, tool: Tool, params: Value) -> Result<Value, CallError>;
}

#[derive(Debug)]
pub(super) enum CallError {
    NotSent(String),
    Rejected(String),
    Unconfirmed(String),
}

impl CallError {
    fn with_tool(self, tool: Tool) -> Self {
        let context = |detail| format!("Eagle {}: {detail}", tool.name());
        match self {
            Self::NotSent(detail) => Self::NotSent(context(detail)),
            Self::Rejected(detail) => Self::Rejected(context(detail)),
            Self::Unconfirmed(detail) => Self::Unconfirmed(context(detail)),
        }
    }
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotSent(detail) | Self::Rejected(detail) | Self::Unconfirmed(detail) => {
                f.write_str(detail)
            }
        }
    }
}

impl From<CallError> for String {
    fn from(error: CallError) -> Self {
        error.to_string()
    }
}

pub(super) struct Loopback;

impl Transport for Loopback {
    fn call(&self, tool: Tool, params: Value) -> Result<Value, CallError> {
        let request = wire_request(tool, params).map_err(CallError::NotSent)?;
        exchange(&request, TIMEOUT, tool)
            .and_then(|(status, envelope)| response_data(tool, status, envelope))
            .map_err(|err| err.with_tool(tool))
    }
}

struct WireRequest {
    address: SocketAddr,
    method: &'static str,
    path: String,
    body: String,
}

fn wire_request(tool: Tool, params: Value) -> Result<WireRequest, String> {
    let (address, method, path, body) = match tool {
        Tool::AppInfo | Tool::Get | Tool::Add => (
            ADDRESS,
            "POST",
            "/api/tools/call".into(),
            ascii_json(&json!({"tool":tool.name(),"params":params}).to_string()),
        ),
        Tool::WebLibrary => (WEB_ADDRESS, "GET", tool.name().into(), String::new()),
        Tool::WebCard => {
            let id = card_id(&params)?;
            (
                WEB_ADDRESS,
                "GET",
                format!("{}?id={id}", tool.name()),
                String::new(),
            )
        }
        Tool::WebUpdate => {
            let id = card_id(&params)?;
            let name = params["name"].as_str().ok_or("missing card name")?;
            let mut body = json!({"id":id,"name":name});
            if let Some(note) = params.get("annotation") {
                body["annotation"] = json!(note.as_str().ok_or("invalid card annotation")?);
            }
            (
                WEB_ADDRESS,
                "POST",
                tool.name().into(),
                ascii_json(&body.to_string()),
            )
        }
    };
    Ok(WireRequest {
        address,
        method,
        path,
        body,
    })
}

fn card_id(params: &Value) -> Result<&str, String> {
    params["id"]
        .as_str()
        .filter(|s| valid_item_id(s))
        .ok_or_else(|| "invalid card ID".into())
}

fn ascii_json(json: &str) -> String {
    use std::fmt::Write as _;
    // The V4 handler converts incoming chunks to strings separately. Escape
    // non-ASCII characters so a split UTF-8 sequence cannot change an import path.
    let mut wire = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_ascii() {
            wire.push(c);
        } else {
            for unit in c.encode_utf16(&mut [0; 2]) {
                let _ = write!(wire, "\\u{unit:04x}");
            }
        }
    }
    wire
}

fn exchange(
    request: &WireRequest,
    timeout: Duration,
    tool: Tool,
) -> Result<(u16, Value), CallError> {
    let WireRequest {
        address,
        method,
        path,
        body,
    } = request;
    let deadline = Instant::now() + timeout;
    let stream = TcpStream::connect_timeout(address, timeout)
        .map_err(|e| CallError::NotSent(format!("connect: {e}")))?;
    let mut stream = DeadlineStream { stream, deadline };
    // The plugin accepts HTTP/1.0. Do not negotiate chunking, redirects,
    // proxies or compression. Connection: close is a request, not a delimiter
    // when the response already declares its length.
    let headers = format!(
        "{method} {path} HTTP/1.0\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream
        .write_all(headers.as_bytes())
        .and_then(|()| stream.write_all(body.as_bytes()))
        .map_err(|e| CallError::Unconfirmed(format!("write HTTP request: {e}")))?;
    read_response(stream, matches!(tool, Tool::WebUpdate)).map_err(CallError::Unconfirmed)
}

struct DeadlineStream {
    stream: TcpStream,
    deadline: Instant,
}

impl DeadlineStream {
    fn remaining(&self) -> io::Result<Duration> {
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "tool call deadline exceeded",
            ));
        }
        Ok(remaining)
    }
}

impl Read for DeadlineStream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(Some(self.remaining()?))?;
        self.stream.read(buffer)
    }
}

impl Write for DeadlineStream {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(Some(self.remaining()?))?;
        self.stream.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

fn response_data(tool: Tool, status: u16, mut envelope: Value) -> Result<Value, CallError> {
    if matches!(tool, Tool::WebUpdate) {
        if envelope["status"] == "error"
            && let Some(message) = envelope["message"]
                .as_str()
                .filter(|m| !m.trim().is_empty())
        {
            return Err(CallError::Rejected(message.to_owned()));
        }
        if status == 200 && envelope["status"] == "success" {
            return Ok(envelope
                .get_mut("data")
                .map(Value::take)
                .unwrap_or(Value::Null));
        }
        return Err(CallError::Unconfirmed(format!(
            "HTTP {status}: no valid Web API update receipt"
        )));
    }
    let ok = match tool {
        Tool::WebLibrary | Tool::WebCard => envelope["status"] == "success",
        Tool::AppInfo | Tool::Get | Tool::Add => envelope["success"] == true,
        Tool::WebUpdate => unreachable!("update response is handled above"),
    };
    if !ok {
        return Err(CallError::Unconfirmed(
            "Eagle rejected request or returned an invalid envelope".into(),
        ));
    }
    envelope
        .get_mut("data")
        .filter(|d| !d.is_null())
        .map(Value::take)
        .ok_or_else(|| CallError::Unconfirmed("missing response data".into()))
}

#[cfg(test)]
fn decode(response: impl Read) -> Result<Value, String> {
    let (status, envelope) = read_response(response, false)?;
    response_data(Tool::Add, status, envelope).map_err(String::from)
}

impl Eagle {
    pub(super) fn add_item(
        &self,
        path: &Path,
        tags: &[&str],
        annotation: &str,
    ) -> Result<String, String> {
        let path = path
            .to_str()
            .ok_or("Eagle INVALID_SOURCE: import path is not Unicode")?;
        let item =
            json!({"source":{"type":"path","path":path},"tags":tags,"annotation":annotation});
        self.check_path()?;
        let response = self
            .transport
            .call(Tool::Add, json!({"items":[item]}))
            .map_err(|e| format!("Eagle WRITE_OUTCOME_UNKNOWN: item_add; {e}"))?;
        import_receipt(&response).map(str::to_owned)
    }
}

fn import_receipt(value: &Value) -> Result<&str, String> {
    let rows = value
        .as_array()
        .filter(|rows| rows.len() == 1)
        .ok_or("Eagle WRITE_OUTCOME_UNKNOWN: invalid write receipt")?;
    rows[0]["itemId"]
        .as_str()
        .filter(|id| rows[0]["success"] == true && valid_item_id(id))
        .ok_or_else(|| {
            "Eagle WRITE_OUTCOME_UNKNOWN: write receipt has no verified success ID".into()
        })
}

#[cfg(test)]
#[path = "tests/web_wire.rs"]
mod web_wire;

#[cfg(test)]
mod tests {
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
}
