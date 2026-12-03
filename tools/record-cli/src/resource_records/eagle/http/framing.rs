//! Bounded HTTP response framing for both Eagle loopback protocols.

use serde_json::Value;
use std::io::{BufRead, BufReader, Read};

const MAX_HEADER: usize = 16 * 1024;
const MAX_RESPONSE: usize = 32 * 1024 * 1024;

pub(super) fn read_response(
    reader: impl Read,
    read_error_envelope: bool,
) -> Result<(u16, Value), String> {
    let mut reader = BufReader::new(reader);
    let header = read_header(&mut reader)?;
    let (status, length) = response_head(&header, read_error_envelope)?;
    let body = read_body(&mut reader, length)?;
    let envelope = serde_json::from_slice(&body).map_err(|_| "invalid HTTP response JSON")?;
    Ok((status, envelope))
}

pub(super) fn read_header(reader: &mut impl BufRead) -> Result<Vec<u8>, String> {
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

fn response_head(header: &[u8], read_error_envelope: bool) -> Result<(u16, Option<usize>), String> {
    let (status, lines) = response_lines(header)?;
    if status != 200 && !(read_error_envelope && (status == 202 || (400..=599).contains(&status))) {
        return Err(format!("HTTP {status}; check Eagle and enabled MCP tools"));
    }
    Ok((status, content_length(lines)?))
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

pub(super) fn parse_status(line: &str) -> Result<u16, String> {
    let mut status = line.splitn(3, ' ');
    if !matches!(status.next(), Some("HTTP/1.0" | "HTTP/1.1")) {
        return Err("invalid HTTP version".into());
    }
    status
        .next()
        .filter(|code| code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| "invalid HTTP status".into())
}

// Both companion routes promise an unencoded, fixed-length representation.
// The route decides when its additional field is required and interprets its value.
pub(super) struct CompanionHead<'a> {
    pub status: u16,
    pub length: u64,
    pub kind: &'a str,
    pub extra: Option<&'a str>,
}

pub(super) fn companion_head<'a>(
    header: &'a [u8],
    extra_name: &str,
) -> Result<CompanionHead<'a>, String> {
    let (status, lines) = response_lines(header)?;
    let mut fields = CompanionFields::default();
    for line in lines {
        fields.insert(line, extra_name)?;
    }
    Ok(CompanionHead {
        status,
        length: decimal_length(fields.length.ok_or("missing companion Content-Length")?)?,
        kind: fields.kind.ok_or("missing companion Content-Type")?,
        extra: fields.extra,
    })
}

#[derive(Default)]
struct CompanionFields<'a> {
    length: Option<&'a str>,
    kind: Option<&'a str>,
    extra: Option<&'a str>,
}

impl<'a> CompanionFields<'a> {
    fn insert(&mut self, line: &'a str, extra_name: &str) -> Result<(), String> {
        let (name, value) = header_field(line)?;
        let slot = match name.to_ascii_lowercase().as_str() {
            "content-length" => &mut self.length,
            "content-type" => &mut self.kind,
            "transfer-encoding" | "content-encoding" => {
                return Err("encoded companion response is unsupported".into());
            }
            name if name == extra_name => &mut self.extra,
            _ => return Ok(()),
        };
        if slot.replace(value).is_some() {
            return Err("duplicate companion HTTP headers".into());
        }
        Ok(())
    }
}

fn response_lines(header: &[u8]) -> Result<(u16, impl Iterator<Item = &str>), String> {
    let mut lines = std::str::from_utf8(header)
        .map_err(|_| "invalid HTTP headers")?
        .strip_suffix("\r\n")
        .ok_or("invalid HTTP headers")?
        .split("\r\n");
    Ok((
        parse_status(lines.next().ok_or("missing HTTP status")?)?,
        lines,
    ))
}

fn header_field(line: &str) -> Result<(&str, &str), String> {
    let (name, value) = line.split_once(':').ok_or("invalid HTTP header")?;
    if name.is_empty() || !name.bytes().all(is_header_token) {
        return Err("invalid HTTP header name".into());
    }
    Ok((name, value.trim_matches([' ', '\t'])))
}

fn content_length<'a>(lines: impl Iterator<Item = &'a str>) -> Result<Option<usize>, String> {
    let mut length = None;
    for line in lines {
        let (name, value) = header_field(line)?;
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

pub(super) fn is_header_token(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

fn parse_length(value: &str) -> Result<usize, String> {
    let length = decimal_length(value)?;
    if length > MAX_RESPONSE as u64 {
        return Err("response exceeds size limit".into());
    }
    Ok(length as usize)
}

fn decimal_length(digits: &str) -> Result<u64, String> {
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid content length".into());
    }
    digits.parse().map_err(|_| "invalid content length".into())
}
