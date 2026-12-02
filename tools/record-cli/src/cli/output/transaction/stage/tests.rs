use super::*;
use crate::git::publish::{FailureKind, ReplacementFailure};
use crate::stage::index_scope::IndexStageError;
use std::path::PathBuf;

#[test]
fn publication_outcomes_do_not_claim_no_change_after_commit_or_unknown_recovery() {
    for (kind, paths, changed) in [
        (FailureKind::Failed, None, false.into()),
        (FailureKind::PartialOrUnknown, None, serde_json::Value::Null),
        (
            FailureKind::CountUnavailable,
            Some(vec![PathBuf::from("selected.md")]),
            true.into(),
        ),
    ] {
        let error = IndexStageError::Publication(ReplacementFailure {
            kind,
            detail: "fixture".into(),
            committed_paths: paths,
        });
        let body = stage_failure_body("all", &error);
        assert_eq!(body["changed"], changed);
    }
}

#[test]
fn stage_diagnostics_identify_unresolved_selector_and_stale_source() {
    use crate::{
        source::RelativePath,
        stage::{StageScope, index_scope::SelectedSourceIssue},
    };
    let path = RelativePath::new("records/index.json").unwrap();
    for (domain, expect_index) in [(Domain::Decision, false), (Domain::Investigation, true)] {
        let output = StageOutput {
            command: "stage",
            json: true,
            domain,
            index_path: &path,
            index_display: "records/index.json",
            scope: StageScope::All,
        };
        let unresolved = IndexStageError::SelectorUnresolved {
            selector: "missing".into(),
        };
        let diagnostic = stage_diagnostic(&output, &unresolved).unwrap();
        assert_eq!(diagnostic.target.as_deref(), Some("missing"));
        assert!(diagnostic.reason.unwrap().contains("missing"));
        assert_eq!(diagnostic.path.is_some(), expect_index);
        let recovery = diagnostic.recovery.unwrap();
        assert!(if expect_index {
            recovery.contains("sync-index")
        } else {
            recovery.contains("Decision IDs")
        });

        let stale = IndexStageError::SelectedSource {
            id: "240229-record".into(),
            path: "records/record.md".into(),
            issue: SelectedSourceIssue::StaleIndex,
        };
        let diagnostic = stage_diagnostic(&output, &stale).unwrap();
        assert_eq!(diagnostic.target.as_deref(), Some("240229-record"));
        assert_eq!(diagnostic.path.as_deref(), Some("records/record.md"));
        assert_eq!(diagnostic.cause_category.as_deref(), Some("index-stale"));
        assert!(diagnostic.recovery.unwrap().contains("sync-index"));
    }
}
