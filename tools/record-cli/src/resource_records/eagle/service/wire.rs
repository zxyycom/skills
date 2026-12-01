use super::*;
use serde::Serialize;
use std::{
    io::Write,
    time::{SystemTime, UNIX_EPOCH},
};

const FORMAT: &str = "resource-records-eagle-service-v1";
const PROBE_TIMEOUT: Duration = Duration::from_secs(8);
const REPLACE_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_RECEIPT: u64 = 8192;

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Outcome {
    Ready,
    Refused,
    SdkRejected,
    SdkSettled,
    SdkError,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Receipt {
    format: String,
    request_id: String,
    item_id: String,
    prior: String,
    next: Option<String>,
    pub(super) outcome: Outcome,
    pub(super) code: String,
}

impl Receipt {
    fn outcome_allowed_for(&self, replacing: bool) -> bool {
        match self.outcome {
            Outcome::Refused => matches!(
                self.code.as_str(),
                "binding" | "expired" | "target" | "candidate" | "path" | "unavailable"
            ),
            Outcome::Ready => !replacing && self.code == "ready",
            Outcome::SdkRejected | Outcome::SdkSettled | Outcome::SdkError => {
                replacing && self.code == "sdk"
            }
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a> {
    format: &'static str,
    action: &'static str,
    request_id: &'a str,
    library: &'a Path,
    library_id: &'a str,
    item_id: &'a str,
    prior: &'a str,
    next: Option<&'a str>,
    expires_at: u128,
}

pub(super) struct Exchange<'a> {
    prior: &'a str,
    action: Action<'a>,
}

enum Action<'a> {
    Probe,
    Replace { next: &'a str, source: &'a Path },
    Display { next: &'a str, bytes: &'a [u8] },
}

impl Action<'_> {
    fn stage_payload(&self, dir: &Path) -> io::Result<()> {
        match self {
            Self::Probe => Ok(()),
            Self::Replace { source, .. } => {
                fs::copy(source, dir.join("fixed-index.json")).map(|_| ())
            }
            Self::Display { bytes, .. } => fs::write(dir.join("managed-display.json"), bytes),
        }
    }
}

impl<'a> Exchange<'a> {
    pub(super) fn probe(prior: &'a str) -> Self {
        Self {
            prior,
            action: Action::Probe,
        }
    }

    pub(super) fn replacement(offer: &'a IndexReplacement<'a>) -> Self {
        Self {
            prior: offer.prior,
            action: Action::Replace {
                next: offer.next,
                source: offer.source,
            },
        }
    }

    pub(super) fn display(prior: &'a str, digest: &'a str, bytes: &'a [u8]) -> Self {
        Self {
            prior,
            action: Action::Display {
                next: digest,
                bytes,
            },
        }
    }

    pub(super) fn send(&self, companion: &Companion) -> Result<Receipt, String> {
        let mailbox = companion.checked_mailbox()?;
        let job = tempfile::Builder::new()
            .prefix("rr-eagle-")
            .tempdir_in(&mailbox)
            .map_err(|e| e.to_string())?;
        self.action
            .stage_payload(job.path())
            .map_err(|e| e.to_string())?;
        let request = self.request(companion, job.path())?;
        publish_request(job.path(), &request)?;
        // A root-directory event wakes the companion only after the job is complete.
        let _wake = tempfile::Builder::new()
            .prefix("wake-")
            .tempfile_in(mailbox)
            .map_err(|e| e.to_string())?;
        let receipt = wait_receipt(&job.path().join("receipt.json"), self.timeout())?;
        request.verify(receipt)
    }

    fn timeout(&self) -> Duration {
        match self.action {
            Action::Probe => PROBE_TIMEOUT,
            Action::Replace { .. } | Action::Display { .. } => REPLACE_TIMEOUT,
        }
    }

    fn request<'b>(
        &'b self,
        companion: &'b Companion,
        dir: &'b Path,
    ) -> Result<Request<'b>, String> {
        let id = dir
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("invalid mailbox request ID")?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?;
        let (action, next) = match self.action {
            Action::Probe => ("probe-v2", None),
            Action::Replace { next, .. } => ("replace", Some(next)),
            Action::Display { next, .. } => ("sync-display", Some(next)),
        };
        Ok(Request {
            format: FORMAT,
            action,
            request_id: id,
            library: &companion.library,
            library_id: &companion.library_id,
            item_id: &companion.item_id,
            prior: self.prior,
            next,
            expires_at: (now + self.timeout()).as_millis(),
        })
    }
}

impl Request<'_> {
    fn verify(&self, receipt: Receipt) -> Result<Receipt, String> {
        if !receipt.outcome_allowed_for(self.next.is_some()) || !self.matches_identity(&receipt) {
            return Err("receipt does not match the bound mailbox request".into());
        }
        Ok(receipt)
    }

    fn matches_identity(&self, receipt: &Receipt) -> bool {
        receipt.format == FORMAT
            && receipt.request_id == self.request_id
            && receipt.item_id == self.item_id
            && receipt.prior == self.prior
            && receipt.next.as_deref() == self.next
    }
}

fn publish_request(dir: &Path, request: &Request<'_>) -> Result<(), String> {
    let payload = serde_json::to_vec(request).map_err(|e| e.to_string())?;
    let mut pending = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    pending.write_all(&payload).map_err(|e| e.to_string())?;
    pending
        .persist_noclobber(dir.join("request.json"))
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub(super) fn wait_receipt(path: &Path, timeout: Duration) -> Result<Receipt, String> {
    let until = Instant::now() + timeout;
    loop {
        match fs::symlink_metadata(path) {
            Ok(meta) if meta.is_file() && meta.len() <= MAX_RECEIPT => return read_receipt(path),
            Ok(_) => return Err("invalid mailbox receipt file".into()),
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.to_string()),
            Err(_) if Instant::now() >= until => {
                return Err("mailbox receipt timed out; request was not replayed".into());
            }
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn read_receipt(path: &Path) -> Result<Receipt, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_RECEIPT + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_RECEIPT {
        return Err("mailbox receipt exceeds size limit".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "malformed mailbox receipt".into())
}
