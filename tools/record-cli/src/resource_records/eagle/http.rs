//! Direct client for the V4 Eagle MCP plugin's loopback tool endpoint.

use super::{Eagle, valid_item_id};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::Path,
    time::{Duration, Instant},
};

const ADDRESS: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 41596);
// One deadline per tool call (connect, request, response), never a write retry.
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_HEADER: usize = 16 * 1024;
const MAX_RESPONSE: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub(super) enum Tool {
    AppInfo,
    Get,
    Add,
    #[cfg(test)]
    Update,
}

impl Tool {
    fn name(self) -> &'static str {
        match self {
            Self::AppInfo => "get_app_info",
            Self::Get => "item_get",
            Self::Add => "item_add",
            #[cfg(test)]
            Self::Update => "item_update",
        }
    }
}

// This is an adapter hook for the Plugin SDK, not an HTTP tool.
// Rejected means the invocation has finished with an explicit failure.
#[derive(PartialEq, Eq)]
pub(super) enum Replacement {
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
    // This is a compare-and-set of an indexed managed display, never a
    // general item_update or a substitution for fixed-index replaceFile.
    fn sync_card_display(&self, _plan: &Value) -> Result<(), String> {
        Err("Eagle UNSUPPORTED: managed display writer unavailable".into())
    }

    #[cfg(test)]
    fn can_publish_legacy_fixture(&self) -> bool {
        false
    }

    fn can_replace_index(&self) -> bool {
        false
    }

    fn probe_index_writer(&self, _prior: &str) -> Result<(), String> {
        Ok(())
    }

    fn replace_index(&self, _request: IndexReplacement<'_>) -> Replacement {
        Replacement::Unconfirmed
    }

    fn call(&self, tool: Tool, params: Value) -> Result<Value, String>;
}

pub(super) struct Loopback;

impl Transport for Loopback {
    fn call(&self, tool: Tool, params: Value) -> Result<Value, String> {
        let request = ascii_json(&json!({"tool":tool.name(), "params":params}).to_string());
        exchange(ADDRESS, &request, TIMEOUT).map_err(|err| format!("Eagle {}: {err}", tool.name()))
    }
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

fn exchange(address: SocketAddr, request: &str, timeout: Duration) -> Result<Value, String> {
    let deadline = Instant::now() + timeout;
    let stream =
        TcpStream::connect_timeout(&address, timeout).map_err(|e| format!("connect: {e}"))?;
    let mut stream = DeadlineStream { stream, deadline };
    // The plugin accepts HTTP/1.0. Do not negotiate chunking, redirects,
    // proxies or compression. Connection: close is a request, not a delimiter
    // when the response already declares its length.
    let headers = format!(
        "POST /api/tools/call HTTP/1.0\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        request.len()
    );
    stream
        .write_all(headers.as_bytes())
        .and_then(|()| stream.write_all(request.as_bytes()))
        .map_err(|e| format!("write HTTP request: {e}"))?;
    read_response(stream)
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

#[derive(Deserialize)]
struct Envelope {
    success: bool,
    data: Option<Value>,
}

#[cfg(test)]
fn decode(response: &[u8]) -> Result<Value, String> {
    read_response(response)
}

fn read_response(reader: impl Read) -> Result<Value, String> {
    let mut reader = BufReader::new(reader);
    let header = read_header(&mut reader)?;
    let length = declared_length(&header)?;
    let body = read_body(&mut reader, length)?;
    let parsed: Envelope = serde_json::from_slice(&body).map_err(|_| "invalid tool response")?;
    if !parsed.success {
        return Err("Eagle rejected tool call".into());
    }
    parsed.data.ok_or_else(|| "missing tool data".into())
}

fn read_header(reader: &mut impl BufRead) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    loop {
        let start = bytes.len();
        reader
            .take((MAX_HEADER - start) as u64)
            .read_until(b'\n', &mut bytes)
            .map_err(|e| format!("read HTTP headers: {e}"))?;
        let line = &bytes[start..];
        if !line.ends_with(b"\r\n") {
            return Err("invalid or oversized HTTP headers".into());
        }
        if line == b"\r\n" && start > 0 {
            bytes.truncate(start);
            return Ok(bytes);
        }
    }
}

fn declared_length(header: &[u8]) -> Result<Option<usize>, String> {
    let head = std::str::from_utf8(header).map_err(|_| "invalid HTTP headers")?;
    let mut lines = head
        .strip_suffix("\r\n")
        .ok_or("invalid HTTP headers")?
        .split("\r\n");
    check_status(lines.next().ok_or("missing HTTP status")?)?;
    content_length(lines)
}

fn read_body(reader: &mut BufReader<impl Read>, length: Option<usize>) -> Result<Vec<u8>, String> {
    let limit = length.unwrap_or(MAX_RESPONSE + 1);
    let mut bytes = Vec::new();
    reader
        .take(limit as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("read HTTP body: {e}"))?;
    if let Some(expected) = length {
        if bytes.len() != expected {
            return Err("incomplete HTTP body".into());
        }
        if !reader.buffer().is_empty() {
            return Err("unexpected bytes after HTTP body".into());
        }
    } else if bytes.len() > MAX_RESPONSE {
        return Err("response exceeds size limit".into());
    }
    Ok(bytes)
}

fn check_status(line: &str) -> Result<(), String> {
    let mut status = line.split_ascii_whitespace();
    if !matches!(status.next(), Some("HTTP/1.0" | "HTTP/1.1")) {
        return Err("invalid HTTP version".into());
    }
    let status = status
        .next()
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or("invalid HTTP status")?;
    if status != 200 {
        return Err(format!("HTTP {status}; check Eagle and enabled MCP tools"));
    }
    Ok(())
}

fn content_length<'a>(lines: impl Iterator<Item = &'a str>) -> Result<Option<usize>, String> {
    let mut length = None;
    for line in lines {
        let (name, value) = line.split_once(':').ok_or("invalid HTTP header")?;
        if name.is_empty() || !name.bytes().all(is_header_token) {
            return Err("invalid HTTP header name".into());
        }
        if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err("unexpected HTTP transfer encoding".into());
        }
        if name.eq_ignore_ascii_case("content-length")
            && length.replace(parse_length(value)?).is_some()
        {
            return Err("duplicate content length".into());
        }
    }
    Ok(length)
}

fn is_header_token(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

fn parse_length(value: &str) -> Result<usize, String> {
    let digits = value.trim_matches([' ', '\t']);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid content length".into());
    }
    let length = digits
        .parse::<usize>()
        .map_err(|_| "invalid content length")?;
    if length > MAX_RESPONSE {
        return Err("response exceeds size limit".into());
    }
    Ok(length)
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
        self.write_item(Tool::Add, item, "itemId")
    }

    #[cfg(test)]
    pub(super) fn update_item(&self, item: Value) -> Result<(), String> {
        let expected = item["id"].clone();
        let actual = self.write_item(Tool::Update, item, "id")?;
        if actual != expected {
            return Err("Eagle WRITE_OUTCOME_UNKNOWN: unexpected item_update receipt ID".into());
        }
        Ok(())
    }

    fn write_item(&self, tool: Tool, item: Value, receipt_id: &str) -> Result<String, String> {
        self.check_path()?;
        let response = self
            .transport
            .call(tool, json!({"items":[item]}))
            .map_err(|e| format!("Eagle WRITE_OUTCOME_UNKNOWN: {}; {e}", tool.name()))?;
        receipt(&response, receipt_id).map(str::to_owned)
    }
}

fn receipt<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    let rows = value
        .as_array()
        .filter(|rows| rows.len() == 1)
        .ok_or("Eagle WRITE_OUTCOME_UNKNOWN: invalid write receipt")?;
    rows[0][field]
        .as_str()
        .filter(|id| rows[0]["success"] == true && valid_item_id(id))
        .ok_or_else(|| {
            "Eagle WRITE_OUTCOME_UNKNOWN: write receipt has no verified success ID".into()
        })
}

#[cfg(test)]
mod tests {
    use super::{ascii_json, decode, read_response};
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
        assert_eq!(read_response(reader).unwrap()[0]["itemId"], "A");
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
