//! Explicit publication and recovery of the library-external main index.
mod confirmation;
mod evidence;
mod recovery;
mod state;
#[cfg(test)]
mod tests;

use super::local_index::{BodyViolation, LocalIndex, LocalSnapshot};
use crate::resource_records::eagle::{
    Eagle, fixed_id_from_env, index,
    service::{DisplayOutcome, DisplayResult},
    sha,
};
use confirmation::confirm_from;
use evidence::{Mark, Observed};
use recovery::restore_from;
use serde::Serialize;
use state::Journal;
use std::path::Path;

pub(in crate::resource_records::eagle) struct ReplaceRequest<'a> {
    pub library: &'a Path,
    pub item_id: &'a str,
    pub source: &'a Path,
    // This is the caller's verified OLD Eagle file SHA, never the local revision.
    pub expected_sha256: Option<&'a str>,
}

pub(in crate::resource_records::eagle) enum ReplaceOutcome {
    Submitted,
    NotInvoked(String),
    Unknown(String),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::resource_records) struct Report {
    library_id: String,
    item_id: String,
    local: LocalStage,
    index: IndexStage,
    display: DisplayStage,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    body_violations: Vec<BodyViolation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state_error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum LocalStage {
    Untouched,
    Unchanged { revision: String },
    Saved { revision: String },
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum IndexStage {
    NotAttempted,
    Submitted {
        candidate_sha256: String,
    },
    Pending {
        candidate_sha256: String,
        detail: String,
    },
    Confirmed {
        target_sha256: String,
    },
    Unchanged {
        target_sha256: String,
    },
    Read {
        target_sha256: String,
    },
    NotInvoked {
        detail: String,
    },
    Unknown {
        candidate_sha256: String,
        detail: String,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum DisplayStage {
    NotAttempted,
    Submitted { items: Vec<DisplayResult> },
    Unchanged { items: Vec<DisplayResult> },
    Incomplete { items: Vec<DisplayResult> },
    Failed { detail: String },
}

impl Report {
    fn new(local: &LocalIndex, item_id: &str) -> Self {
        Self {
            library_id: local.library_id().into(),
            item_id: item_id.into(),
            local: LocalStage::Untouched,
            index: IndexStage::NotAttempted,
            display: DisplayStage::NotAttempted,
            body_violations: Vec::new(),
            state_error: None,
        }
    }

    pub fn succeeded(&self) -> bool {
        self.state_error.is_none()
            && (self.body_violations.is_empty() || matches!(self.index, IndexStage::Read { .. }))
            && !matches!(
                self.index,
                IndexStage::Unknown { .. }
                    | IndexStage::Pending { .. }
                    | IndexStage::NotInvoked { .. }
                    | IndexStage::NotAttempted
            )
            && !matches!(
                self.display,
                DisplayStage::Failed { .. } | DisplayStage::Incomplete { .. }
            )
    }

    fn update_display(&mut self, eagle: &Eagle, snapshot: &LocalSnapshot) {
        self.body_violations = LocalIndex::body_violations(&snapshot.manifest);
        if !self.body_violations.is_empty() {
            return;
        }
        self.display = match eagle.sync_published_display(&snapshot.manifest, &self.item_id) {
            Ok(items) => DisplayStage::from_items(items),
            Err(detail) => DisplayStage::Failed { detail },
        };
    }
}

impl DisplayStage {
    fn from_items(items: Vec<DisplayResult>) -> Self {
        let mut submitted = false;
        for item in &items {
            match item.outcome {
                DisplayOutcome::Submitted { .. } => submitted = true,
                DisplayOutcome::Unchanged { .. } => {}
                _ => return Self::Incomplete { items },
            }
        }
        if submitted {
            Self::Submitted { items }
        } else {
            Self::Unchanged { items }
        }
    }
}

pub(in crate::resource_records) fn sync(
    local: &LocalIndex,
    expected: Option<&str>,
) -> Result<Report, String> {
    let item = fixed_id_from_env()?.ok_or(index::INDEX_REQUIRED)?;
    let eagle = local.open_media()?;
    Sync {
        local,
        eagle: &eagle,
        expected,
    }
    .run(Journal::open(local, &item)?)
}

pub(in crate::resource_records) fn restore(local: &LocalIndex) -> Result<Report, String> {
    let item = fixed_id_from_env()?.ok_or(index::INDEX_REQUIRED)?;
    let eagle = local.open_media()?;
    restore_from(local, &eagle, Journal::open(local, &item)?)
}

pub(in crate::resource_records) fn confirm(
    local: &LocalIndex,
    display: bool,
) -> Result<Report, String> {
    let item = fixed_id_from_env()?.ok_or(index::INDEX_REQUIRED)?;
    let eagle = local.open_media()?;
    confirm_from(local, &eagle, Journal::open(local, &item)?, display)
}

struct Sync<'a> {
    local: &'a LocalIndex,
    eagle: &'a Eagle,
    expected: Option<&'a str>,
}

impl Sync<'_> {
    fn run(self, mut journal: Journal) -> Result<Report, String> {
        let mut report = Report::new(self.local, journal.item());
        if journal.restoring_from().is_some() {
            return Err("Eagle RESTORE_CONFLICT: interrupted local install; complete explicit restore before publishing".into());
        }
        if let Some(pending) = journal.pending_receipt() {
            let candidate_sha256 = pending.candidate.target_sha256.clone();
            let action = "run `sync --confirm` on this fixed target";
            report.index = if pending.submitted {
                IndexStage::Pending {
                    candidate_sha256,
                    detail: format!("replacement already submitted; {action}"),
                }
            } else {
                let detail = pending
                    .unknown
                    .as_deref()
                    .unwrap_or("no replacement response was recorded");
                IndexStage::Unknown {
                    candidate_sha256,
                    detail: format!("{detail}; {action}"),
                }
            };
            return Ok(report);
        }
        self.publish_snapshot(&mut journal, &mut report)?;
        Ok(report)
    }

    fn publish_snapshot(&self, journal: &mut Journal, report: &mut Report) -> Result<(), String> {
        // Snapshot only after qualification. The edit lock is released before any network write.
        let snapshot = self.local.edit()?.require()?;
        report.local = LocalStage::Unchanged {
            revision: snapshot.projection.revision.clone(),
        };
        report.body_violations = LocalIndex::body_violations(&snapshot.manifest);
        if !report.body_violations.is_empty() {
            return Ok(());
        }
        let mark = Mark::local(&snapshot)?;
        journal.check_publish(&mark, self.expected)?;
        if let Some(current) = journal
            .confirmed()
            .filter(|m| m.manifest_sha256 == mark.manifest_sha256)
        {
            report.index = IndexStage::Unchanged {
                target_sha256: current.target_sha256.clone(),
            };
        } else {
            self.replace(journal, &snapshot, mark, report)?;
        }
        Ok(())
    }

    fn replace(
        &self,
        journal: &mut Journal,
        snapshot: &LocalSnapshot,
        mut mark: Mark,
        report: &mut Report,
    ) -> Result<(), String> {
        if let Some(detail) = self.eagle.transport.replica_write_unavailable() {
            report.index = IndexStage::NotInvoked { detail };
            return Ok(());
        }
        let parent = journal
            .confirmed()
            .map(|m| m.target_sha256.as_str())
            .or(self.expected);
        let bytes = index::encode_fixed(Some(journal.item()), parent, None, &snapshot.manifest);
        if bytes.len() as u64 > index::MAX_INDEX {
            return Err("Eagle INDEX_CAPACITY: fixed replica exceeds size limit".into());
        }
        mark.target_sha256 = sha(&bytes);
        let source = journal.stage(&mark, &bytes, self.expected)?;
        let outcome = self.eagle.transport.replace_replica(ReplaceRequest {
            library: self.local.library_path(),
            item_id: journal.item(),
            source: &source,
            expected_sha256: self.expected,
        });
        Self::record_replacement(journal, mark, outcome, report);
        Ok(())
    }

    fn record_replacement(
        journal: &mut Journal,
        mark: Mark,
        outcome: ReplaceOutcome,
        report: &mut Report,
    ) {
        report.state_error = match outcome {
            ReplaceOutcome::Submitted => {
                report.index = IndexStage::Submitted {
                    candidate_sha256: mark.target_sha256,
                };
                journal.record_submitted()
            }
            ReplaceOutcome::NotInvoked(detail) => {
                report.index = IndexStage::NotInvoked { detail };
                let path = journal.candidate(&mark.target_sha256);
                journal
                    .clear_pending()
                    .and_then(|()| state::remove_candidate(&path))
            }
            ReplaceOutcome::Unknown(detail) => {
                report.index = IndexStage::Unknown {
                    candidate_sha256: mark.target_sha256,
                    detail: detail.clone(),
                };
                journal.record_unknown(detail)
            }
        }
        .err();
    }
}
