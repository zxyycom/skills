//! Companion diagnostic bodies use strict framing and contain only bounded, displayable text.

use super::framing::CompanionHead;
use serde::Deserialize;
use std::io::Read;

pub(super) fn read_json_body<T: serde::de::DeserializeOwned>(
    mut reader: impl Read,
    head: &CompanionHead<'_>,
) -> Result<T, String> {
    const MAX_RECEIPT: u64 = 4096;
    if !head.kind.eq_ignore_ascii_case("application/json") {
        return Err("invalid companion diagnostic Content-Type".into());
    }
    if !(1..=MAX_RECEIPT).contains(&head.length) {
        return Err("invalid companion diagnostic Content-Length".into());
    }
    let mut body = vec![0; head.length as usize];
    reader
        .read_exact(&mut body)
        .map_err(|e| format!("read companion diagnostic body: {e}"))?;
    if reader
        .read(&mut [0])
        .map_err(|e| format!("verify end of companion diagnostic body: {e}"))?
        != 0
    {
        return Err("unexpected bytes after companion diagnostic body".into());
    }
    serde_json::from_slice(&body).map_err(|_| "invalid companion diagnostic JSON".into())
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Stage {
    Request,
    Session,
    Lookup,
    OriginalOpen,
    WriteGate,
    ReplaceSource,
    ReplacePrecondition,
    ReplaceSdk,
}

impl Stage {
    fn name(&self) -> &'static str {
        match self {
            Self::Request => "request",
            Self::Session => "session",
            Self::Lookup => "lookup",
            Self::OriginalOpen => "original-open",
            Self::WriteGate => "write-gate",
            Self::ReplaceSource => "replace-source",
            Self::ReplacePrecondition => "replace-precondition",
            Self::ReplaceSdk => "replace-sdk",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Diagnostic {
    pub(super) stage: Stage,
    code: Option<String>,
    message: String,
}

impl Diagnostic {
    pub(super) fn detail(&self, token: &str) -> String {
        let message = safe_message(&self.message, token);
        match self.code.as_deref().filter(|code| {
            !code.is_empty()
                && code.len() <= 40
                && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        }) {
            Some(code) => format!("{} [{code}]: {message}", self.stage.name()),
            None => format!("{}: {message}", self.stage.name()),
        }
    }
}

fn safe_message(value: &str, token: &str) -> String {
    let lower = value.to_ascii_lowercase();
    if ["\"token\"", "\"session\""].into_iter().any(|key| {
        lower
            .match_indices(key)
            .any(|(index, _)| lower[index + key.len()..].trim_start().starts_with(':'))
    }) {
        return "details omitted because they contain settings or credentials".into();
    }
    let clean: String = value
        .chars()
        .map(|c| match c {
            c if c.is_control() => ' ',
            '\u{061c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => ' ',
            c => c,
        })
        .collect();
    let mut message = clean.replace(token, "[redacted]");
    redact_bearer(&mut message);
    let clean: String = message.chars().take(500).collect();
    let clean = clean.trim();
    if clean.is_empty() {
        "no diagnostic message"
    } else {
        clean
    }
    .into()
}

fn redact_bearer(message: &mut String) {
    const PREFIX: &str = "bearer ";
    const REDACTED: &str = "[redacted]";
    let mut start = 0;
    while let Some(index) = message[start..].to_ascii_lowercase().find(PREFIX) {
        let begin = start + index + PREFIX.len();
        let credential = message[begin..].trim_start();
        if credential.is_empty() {
            break;
        }
        let offset = message.len() - credential.len();
        let end = credential
            .find(char::is_whitespace)
            .map_or(message.len(), |i| offset + i);
        message.replace_range(begin..end, REDACTED);
        start = begin + REDACTED.len();
    }
}
