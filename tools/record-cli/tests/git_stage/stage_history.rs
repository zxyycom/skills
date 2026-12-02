use super::*;

use stage_decision_fixture::dr_index_for;
use stage_investigation_fixture::{Report, report_index};

#[derive(Clone, Copy)]
enum HistoricalMember {
    AmbiguousDecision,
    FormalInvestigation,
}

impl HistoricalMember {
    fn historical_path(self) -> &'static str {
        match self {
            Self::AmbiguousDecision => "archive/old.md",
            Self::FormalInvestigation => "old-report.md",
        }
    }

    fn workspace_index(self) -> (&'static str, Vec<u8>) {
        match self {
            Self::AmbiguousDecision => (
                "decision-index.json",
                dr_index_for(&[(
                    "240229-record",
                    "record.md",
                    include_str!("../fixtures/git-stage/documents/decision.md"),
                )]),
            ),
            Self::FormalInvestigation => (
                "investigation-index.json",
                report_index(&[Report {
                    id: "240229-record",
                    path: "record.md",
                    title: "Old title",
                    markdown: include_str!("../fixtures/git-stage/documents/report.md"),
                    resources: &[],
                }]),
            ),
        }
    }
}

fn historical_missing_fixture(member: HistoricalMember) -> (tempfile::TempDir, &'static str) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let historical_name = member.historical_path();
    let historical_path = root.join("records").join(historical_name);
    fs::create_dir_all(historical_path.parent().unwrap()).unwrap();
    let raw = raw_git_fixture("historical/formal.txt");
    fs::copy(raw, historical_path).unwrap();
    commit_fixture(root);
    let spec = format!("HEAD:records/{historical_name}");
    let oid = String::from_utf8(git(root, &["rev-parse", &spec])).unwrap();
    let oid = oid.trim();
    fs::remove_file(root.join(".git/objects").join(&oid[..2]).join(&oid[2..])).unwrap();
    let (index_name, index) = member.workspace_index();
    fs::write(root.join("records").join(index_name), index).unwrap();
    git(root, &["add", "--", &format!("records/{index_name}")]);
    (dir, index_name)
}

#[test]
fn historical_missing_index_is_not_treated_as_empty_for_ambiguous_or_formal_members() {
    use record_cli::{
        source::{RelativePath, open_root},
        stage::{
            StageScope, decision_scope::stage_decisions, index_scope::IndexStageError,
            investigation_scope::stage_investigations,
        },
    };
    for member in [
        HistoricalMember::AmbiguousDecision,
        HistoricalMember::FormalInvestigation,
    ] {
        let (dir, index_name) = historical_missing_fixture(member);
        let root = dir.path();
        let before = fs::read(root.join(".git/index")).unwrap();
        let handle = open_root(root).unwrap();
        let path = RelativePath::new(format!("records/{index_name}")).unwrap();
        let selected = ["240229-record".into()];
        let (result, ambiguous) = match member {
            HistoricalMember::AmbiguousDecision => (
                stage_decisions(&handle, &path, &selected, StageScope::All),
                true,
            ),
            HistoricalMember::FormalInvestigation => (
                stage_investigations(&handle, &path, &selected, StageScope::Domain),
                false,
            ),
        };
        assert!(matches!(
            result,
            Err(IndexStageError::HistoricalIndexMissing { namespace_indeterminate })
                if namespace_indeterminate == ambiguous
        ));
        assert_eq!(fs::read(root.join(".git/index")).unwrap(), before);
    }
}
