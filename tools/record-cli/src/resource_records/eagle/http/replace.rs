//! The companion replacement is sent once. An accepted receipt acknowledges submission only.

#[cfg(test)]
mod tests;

use super::{
    MAX_CONTROL, companion,
    feedback::{self, Diagnostic, Stage},
    framing, settings, valid_item_id,
};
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

// An Err proves that no replacement request bytes were sent. Errors past that boundary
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
    let mut stream = companion::connect(settings.address(), &session.token)?;
    settings
        .verify_unchanged(&read)
        .map_err(|detail| format!("verify replacement session before send: {detail}"))?;
    let reply = companion::send_control(
        &mut stream,
        settings.address(),
        "/v2/replace",
        &session.token,
        &body,
    )
    .map_err(|e| format!("send replacement request: {e}"))
    .and_then(|()| read_receipt(stream, &session.token));
    if let Err(detail) = settings.verify_unchanged(&read) {
        return Ok(ReplaceOutcome::Unknown(format!(
            "verify replacement session after send: {detail}"
        )));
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
    Submitted {},
    Rejected {},
    NotInvoked {
        #[serde(default)]
        reason: Reason,
        diagnostic: Option<Diagnostic>,
    },
    Unknown {
        diagnostic: Option<Diagnostic>,
    },
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Reason {
    #[default]
    #[serde(skip)]
    Unspecified,
    Busy,
}

fn read_receipt(reader: impl Read, token: &str) -> Result<ReplaceOutcome, String> {
    let mut reader = BufReader::new(reader);
    let header = framing::read_header(&mut reader)?;
    let head = framing::companion_head(&header, "connection")?;
    if !head.extra.is_some_and(|v| v.eq_ignore_ascii_case("close")) {
        return Err("invalid replacement receipt Connection".into());
    }
    let receipt = feedback::read_json_body(reader, &head)?;
    classify_receipt(head.status, receipt, token)
}

fn classify_receipt(status: u16, receipt: Receipt, token: &str) -> Result<ReplaceOutcome, String> {
    let detail = |summary: String, diagnostic: Option<Diagnostic>| match diagnostic {
        Some(diagnostic) => format!("{summary}; {}", diagnostic.detail(token)),
        None => summary,
    };
    const INVALID_RECEIPT: &str = "replacement receipt does not match its HTTP status";
    match (status, receipt) {
        (202, Receipt::Submitted {}) => Ok(ReplaceOutcome::Submitted),
        (404, Receipt::Rejected {}) => Ok(ReplaceOutcome::NotInvoked(
            "original service does not support submit-only replacement; update the plugin and CLI together".into(),
        )),
        (400..=599, Receipt::NotInvoked { reason, diagnostic }) => {
            let summary =
                refusal_summary(status, reason, diagnostic.as_ref()).ok_or(INVALID_RECEIPT)?;
            Ok(ReplaceOutcome::NotInvoked(detail(summary, diagnostic)))
        }
        (502, Receipt::Unknown { diagnostic })
            if diagnostic
                .as_ref()
                .is_none_or(|diag| diag.stage == Stage::ReplaceSdk) =>
        {
            Ok(ReplaceOutcome::Unknown(detail(
                format!("replacement SDK outcome unknown (HTTP {status})"),
                diagnostic,
            )))
        }
        _ => Err(INVALID_RECEIPT.into()),
    }
}

fn refusal_summary(status: u16, reason: Reason, diagnostic: Option<&Diagnostic>) -> Option<String> {
    match reason {
        Reason::Busy
            if status == 409 && diagnostic.is_none_or(|diag| diag.stage == Stage::WriteGate) =>
        {
            Some("replacement service is busy (HTTP 409)".into())
        }
        Reason::Unspecified if pre_sdk_diagnostic(status, diagnostic) => Some(format!(
            "replacement service did not invoke the SDK (HTTP {status})"
        )),
        _ => None,
    }
}

fn pre_sdk_diagnostic(status: u16, diagnostic: Option<&Diagnostic>) -> bool {
    match diagnostic {
        Some(diag) => matches!(
            diag.stage,
            Stage::Request
                | Stage::Session
                | Stage::Lookup
                | Stage::ReplaceSource
                | Stage::ReplacePrecondition
        ),
        None => status < 500,
    }
}
