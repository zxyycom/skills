//! The plugin promises a plain binary representation with one safe UTF-8 basename.

use super::super::framing::companion_head;

pub(super) fn original_headers(header: &[u8]) -> Result<(u64, String), String> {
    let head = companion_head(header, "content-disposition")?;
    if head.status != 200 {
        return Err(format!("original service returned HTTP {}", head.status));
    }
    if !head.kind.eq_ignore_ascii_case("application/octet-stream") {
        return Err("missing or invalid original Content-Type".into());
    }
    Ok((
        head.length,
        decode_disposition(head.extra.ok_or("missing original Content-Disposition")?)?,
    ))
}

fn decode_disposition(field: &str) -> Result<String, String> {
    let (kind, name) = field
        .split_once(';')
        .ok_or("invalid original Content-Disposition")?;
    if !kind.trim().eq_ignore_ascii_case("attachment") {
        return Err("invalid original Content-Disposition".into());
    }
    let (attribute, value) = name
        .trim()
        .split_once('=')
        .ok_or("missing original filename*")?;
    let (charset, encoded) = value
        .split_once("''")
        .ok_or("invalid original filename* charset")?;
    if !attribute.eq_ignore_ascii_case("filename*") || !charset.eq_ignore_ascii_case("UTF-8") {
        return Err("original filename* must declare UTF-8".into());
    }
    safe_basename(decode_filename(encoded)?)
}

fn safe_basename(value: String) -> Result<String, String> {
    if value.trim().is_empty()
        || value.ends_with([' ', '.'])
        || value.contains(['/', '\\', ':', '<', '>', '"', '|', '?', '*'])
        || value.chars().any(char::is_control)
        || value.encode_utf16().count() > 255
        || reserved_basename(&value)
    {
        return Err("unsafe original basename".into());
    }
    Ok(value)
}

fn decode_filename(encoded: &str) -> Result<String, String> {
    let mut decoded = Vec::with_capacity(encoded.len());
    let mut bytes = encoded.bytes();
    while let Some(byte) = bytes.next() {
        let byte = match byte {
            b'%' => {
                let high = bytes
                    .next()
                    .and_then(hex)
                    .ok_or("invalid original filename* escape")?;
                let low = bytes
                    .next()
                    .and_then(hex)
                    .ok_or("invalid original filename* escape")?;
                (high << 4) | low
            }
            b if b.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&b) => b,
            _ => return Err("invalid original filename* character".into()),
        };
        decoded.push(byte);
    }
    String::from_utf8(decoded).map_err(|_| "invalid UTF-8 original filename*".into())
}

fn hex(byte: u8) -> Option<u8> {
    (byte as char).to_digit(16).map(|n| n as u8)
}

fn reserved_basename(name: &str) -> bool {
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        base.strip_prefix(prefix).is_some_and(|tail| {
            matches!(
                tail,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    })
}
