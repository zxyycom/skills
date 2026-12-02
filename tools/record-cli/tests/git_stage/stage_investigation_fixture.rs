//! Source and index fixtures for Investigation staging.
use record_cli::{
    domains::{
        investigation::{Definition, InvestigationState},
        name_from_id,
    },
    index::{self, DomainDefinition, IndexV4, Revision},
    source_revision::{self, Domain},
};
use std::collections::BTreeMap;

pub(super) struct Report<'a> {
    pub id: &'a str,
    pub path: &'a str,
    pub title: &'a str,
    pub markdown: &'a str,
    pub resources: &'a [&'a str],
}

pub(super) fn report_index(reports: &[Report<'_>]) -> Vec<u8> {
    let definition = Definition;
    let mut entries = BTreeMap::new();
    let mut revisions = BTreeMap::new();
    for report in reports {
        entries.insert(report.id.to_owned(), report_state(report));
        revisions.insert(
            report.id.to_owned(),
            source_revision::fingerprint(
                Domain::Investigation,
                report.id,
                report.path,
                report.markdown,
            ),
        );
    }
    let index = index::build_index(
        IndexV4 {
            schema_version: 4,
            namespace: definition.namespace().into(),
            definition_version: definition.definition_version(),
            metadata: serde_json::json!({}),
            source_revision: Revision {
                metadata: source_revision::metadata_fingerprint(Domain::Investigation),
                entries: revisions,
            },
            entries,
        },
        &definition,
    )
    .unwrap();
    index::serialize_index(&index, &definition).unwrap()
}

fn report_state(report: &Report<'_>) -> InvestigationState {
    InvestigationState {
        formed_at: "2024-02-29T00:00:00Z".into(),
        name: name_from_id(report.id).into(),
        question: "Question".into(),
        relations: Vec::new(),
        resource_ids: report
            .resources
            .iter()
            .copied()
            .map(str::to_owned)
            .collect(),
        source_path: report.path.into(),
        tags: vec!["tag".into()],
        title: report.title.into(),
    }
}
