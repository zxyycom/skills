//! Bounded HTTP response framing for both Eagle loopback protocols.

use serde_json::Value;
use std::io::{BufRead, BufReader, Read};

const MAX_HEADER: usize = 16 * 1024;
const MAX_RESPONSE: usize = 32 * 1024 * 1024;

pub(super) fn read_response(reader: impl Read) -> Result<Value, String> {
    let mut reader = BufReader::new(reader);
    let header = read_header(&mut reader)?;
    let length = declared_length(&header)?;
    let body = read_body(&mut reader, length)?;
    serde_json::from_slice(&body).map_err(|_| "invalid HTTP response JSON".into())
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
