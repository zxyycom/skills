//! The companion replacement is sent once; only a complete, stable receipt confirms its outcome.

#[cfg(test)]
mod tests;

use super::{MAX_CONTROL, connect_companion, framing, send_control, settings, valid_item_id};
use crate::resource_records::eagle::{
    library_binding, valid_hash, within,
    write::replica::{ReplaceOutcome, ReplaceRequest},
};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use serde_json::json;
use std::{
    io::{BufReader, Read},
    path::Path,
};

pub(super) fn send(offer: ReplaceRequest<'_>) -> ReplaceOutcome {
    match settings::local_reader() {
        Ok(read) => send_with(offer, read),
        Err(error) => ReplaceOutcome::NotInvoked(error),
    }
}

fn send_with(offer: ReplaceRequest<'_>, read: settings::SettingsReader) -> ReplaceOutcome {
    prepare_and_send(offer, read).unwrap_or_else(ReplaceOutcome::NotInvoked)
}

// An Err proves that no request bytes were sent. Errors past that boundary
// cannot prove non-invocation, even if the client never received an acknowledgement.
fn prepare_and_send(
    offer: ReplaceRequest<'_>,
    read: settings::SettingsReader,
) -> Result<ReplaceOutcome, String> {
    let body = request_body(&offer)?;
    let settings = read()?;
    let session = settings.bound_session(offer.library)?;
    if !session.permits_replace() {
        return Err(
            "original service session is read-only; start it in authorized read-write mode".into(),
        );
    }
    let mut stream =
        connect_companion(&settings).map_err(|e| format!("connect to replacement service: {e}"))?;
    if !settings.unchanged(&read) {
        return Err("replacement session changed or is unavailable before send".into());
    }
    let reply = send_control(
        &mut stream,
        settings.address(),
        "/v1/replace",
        &session.token,
        &body,
    )
    .map_err(|e| format!("send replacement request: {e}"))
    .and_then(|()| read_receipt(stream));
    if !settings.unchanged(&read) {
        return Ok(ReplaceOutcome::Unknown(
            "replacement session changed or is unavailable after send".into(),
        ));
    }
    Ok(reply.unwrap_or_else(ReplaceOutcome::Unknown))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Control<'a> {
    library_path: &'a Path,
    item_id: &'a str,
    source_path: &'a Path,
    #[serde(skip_serializing_if = "Option::is_none")]
    expected_sha256: Option<&'a str>,
}

fn request_body(offer: &ReplaceRequest<'_>) -> Result<String, String> {
    if !valid_item_id(offer.item_id) || offer.expected_sha256.is_some_and(|sha| !valid_hash(sha)) {
        return Err("invalid replacement item ID or expected SHA-256".into());
    }
    let source = library_binding(offer.source).map_err(|_| "invalid replacement source path")?;
    let library = library_binding(offer.library)?;
    if within(&source, &library) {
        return Err("replacement source is inside the bound library".into());
    }
    let body = serde_json::to_string(&Control {
        library_path: &library,
        item_id: offer.item_id,
        source_path: &source,
        expected_sha256: offer.expected_sha256,
    })
    .map_err(|_| "invalid replacement control JSON")?;
    if body.len() > MAX_CONTROL {
        return Err("replacement request exceeds 64 KiB".into());
    }
    Ok(body)
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
enum Receipt {
    Applied {},
    NotInvoked {
        #[serde(default)]
        reason: Reason,
    },
    Unknown {},
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Reason {
    #[default]
    #[serde(skip)]
    Unspecified,
    Busy,
}

fn read_receipt(reader: impl Read) -> Result<ReplaceOutcome, String> {
    let mut reader = BufReader::new(reader);
    let header = framing::read_header(&mut reader)?;
    let (status, length) = receipt_head(&header)?;
    let mut body = vec![0; length];
    reader
        .read_exact(&mut body)
        .map_err(|_| "incomplete replacement receipt")?;
    if reader
        .read(&mut [0u8; 1])
        .map_err(|_| "cannot verify the end of the replacement receipt")?
        != 0
    {
        return Err("unexpected bytes after replacement receipt".into());
    }
    let receipt = serde_json::from_slice(&body).map_err(|_| "invalid replacement receipt JSON")?;
    classify_receipt(status, receipt)
}

fn classify_receipt(status: u16, receipt: Receipt) -> Result<ReplaceOutcome, String> {
    match (status, receipt) {
        (200, Receipt::Applied {}) => Ok(ReplaceOutcome::Applied),
        (
            409,
            Receipt::NotInvoked {
                reason: Reason::Busy,
            },
        ) => Ok(ReplaceOutcome::NotInvoked(
            "replacement service is busy".into(),
        )),
        (
            400..=499,
            Receipt::NotInvoked {
                reason: Reason::Unspecified,
            },
        ) => Ok(ReplaceOutcome::NotInvoked(format!(
            "replacement service did not invoke the SDK (HTTP {status})"
        ))),
        (500..=599, Receipt::Unknown {}) => Ok(ReplaceOutcome::Unknown(format!(
            "replacement SDK outcome unknown (HTTP {status})"
        ))),
        _ => Err("replacement receipt does not match its HTTP status".into()),
    }
}

fn receipt_head(header: &[u8]) -> Result<(u16, usize), String> {
    const MAX_RECEIPT: u64 = 4096;
    let head = framing::companion_head(header, "connection")?;
    if !head.kind.eq_ignore_ascii_case("application/json")
        || !head.extra.is_some_and(|v| v.eq_ignore_ascii_case("close"))
    {
        return Err("invalid replacement receipt Content-Type or Connection".into());
    }
    if !(1..=MAX_RECEIPT).contains(&head.length) {
        return Err("invalid replacement receipt Content-Length".into());
    }
    Ok((head.status, head.length as usize))
}
