//! Loopback HTTP: plugin original streams, V4 tools for imports and metadata, and Web API v2.

mod framing;
mod original;
mod replace;
mod settings;
mod web_update;
use framing::read_response;
pub(super) use original::Original;
#[cfg(test)]
pub(super) use original::fixture_original;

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
const MAX_CONTROL: usize = 64 * 1024;

#[cfg(all(test, windows))]
static NATIVE_FIXTURE_PORT: std::sync::OnceLock<u16> = std::sync::OnceLock::new();

#[cfg(all(test, windows))]
pub(in crate::resource_records) fn set_native_fixture_port(port: u16) {
    assert!(![0, ADDRESS.port(), WEB_ADDRESS.port()].contains(&port));
    NATIVE_FIXTURE_PORT
        .set(port)
        .expect("one fixture per CLI child");
}

fn native_address() -> SocketAddr {
    #[cfg(all(test, windows))]
    if let Some(&port) = NATIVE_FIXTURE_PORT.get() {
        return SocketAddr::new(ADDRESS.ip(), port);
    }
    ADDRESS
}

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

// Explicit historical maintenance fixtures, not the production transport.
#[cfg(test)]
pub(super) enum Replacement {
    Rejected,
    Unconfirmed,
}

#[cfg(test)]
pub(super) struct IndexReplacement<'a> {
    pub(super) library: &'a Path,
    pub(super) id: &'a str,
    pub(super) prior: &'a str,
    pub(super) source: &'a Path,
}

pub(super) trait Transport {
    fn original(&self, _library: &Path, _id: &str) -> Result<Original, String> {
        Err("Eagle ORIGINAL_UNAVAILABLE: no original-stream transport".into())
    }

    #[cfg(test)]
    fn can_replace_index(&self) -> bool {
        false
    }

    #[cfg(test)]
    fn replace_index(&self, _request: IndexReplacement<'_>) -> Replacement {
        Replacement::Unconfirmed
    }

    fn replica_write_unavailable(&self) -> Option<String> {
        Some("Eagle UNSUPPORTED: explicit replica replacement transport is not enabled".into())
    }

    fn replace_replica(
        &self,
        _request: super::write::replica::ReplaceRequest<'_>,
    ) -> super::write::replica::ReplaceOutcome {
        super::write::replica::ReplaceOutcome::NotInvoked(
            "Eagle UNSUPPORTED: explicit replica replacement transport is not enabled".into(),
        )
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
    fn original(&self, library: &Path, id: &str) -> Result<Original, String> {
        original::open(library, id)
    }

    fn replica_write_unavailable(&self) -> Option<String> {
        None // Capability is checked for the actual target immediately before sending.
    }

    fn replace_replica(
        &self,
        request: super::write::replica::ReplaceRequest<'_>,
    ) -> super::write::replica::ReplaceOutcome {
        replace::send(request)
    }

    fn call(&self, tool: Tool, params: Value) -> Result<Value, CallError> {
        let request = wire_request(tool, params).map_err(CallError::NotSent)?;
        exchange(&request, TIMEOUT, tool)
            .and_then(|(status, envelope)| response_data(tool, status, envelope))
            .map_err(|err| err.with_tool(tool))
    }
}

fn connect_companion(settings: &settings::Settings) -> io::Result<DeadlineStream> {
    let deadline = Instant::now() + TIMEOUT;
    let stream = TcpStream::connect_timeout(&settings.address(), TIMEOUT)?;
    Ok(DeadlineStream { stream, deadline })
}

fn send_control(
    stream: &mut DeadlineStream,
    address: SocketAddr,
    route: &str,
    token: &str,
    body: &str,
) -> io::Result<()> {
    write!(
        stream,
        "POST {route} HTTP/1.0\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n",
        body.len(),
    )?;
    stream.write_all(body.as_bytes())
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
            native_address(),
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
        Tool::WebUpdate => (
            WEB_ADDRESS,
            "POST",
            tool.name().into(),
            web_update::body(&params)?,
        ),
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
        return web_update::response(status, envelope);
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
#[path = "tests/published_display_wire.rs"]
mod published_display_wire;

#[cfg(test)]
mod tests;
