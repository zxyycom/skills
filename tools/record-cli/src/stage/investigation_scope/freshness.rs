use super::*;

/// Bind an observed report to its selected validated index entry.
pub(super) fn verify_source(
    source: &source::SourceSnapshot,
    id: &str,
    state: &InvestigationState,
    workspace: &ValidatedIndex<InvestigationState>,
) -> Result<(), IndexStageError> {
    let parsed = parse_established(&source.bytes, id, &state.source_path).map_err(|reason| {
        IndexStageError::SelectedSource {
            id: id.to_owned(),
            path: source.path.as_path().to_owned(),
            issue: crate::stage::index_scope::SelectedSourceIssue::Invalid(reason),
        }
    })?;
    if parsed.state != *state
        || source_revision::fingerprint(
            source_revision::Domain::Investigation,
            id,
            &state.source_path,
            &parsed.markdown,
        ) != workspace.index().source_revision.entries[id]
    {
        return Err(IndexStageError::SelectedSource {
            id: id.to_owned(),
            path: source.path.as_path().to_owned(),
            issue: crate::stage::index_scope::SelectedSourceIssue::StaleIndex,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::{DomainDefinition, IndexV4, Revision, build_index};

    #[test]
    fn observed_report_must_match_both_published_fields_and_body_revision() {
        let id = "240229-report";
        let path = "report.md";
        let doc =
            include_str!("../../../tests/fixtures/git-stage/documents/report-no-resources.md");
        let parsed = parse_established(doc.as_bytes(), id, path).unwrap();
        let state = parsed.state;
        let def = Definition;
        let index = build_index(
            IndexV4 {
                schema_version: 4,
                namespace: def.namespace().into(),
                definition_version: def.definition_version(),
                metadata: serde_json::json!({}),
                source_revision: Revision {
                    metadata: source_revision::metadata_fingerprint(
                        source_revision::Domain::Investigation,
                    ),
                    entries: BTreeMap::from([(
                        id.to_owned(),
                        source_revision::fingerprint(
                            source_revision::Domain::Investigation,
                            id,
                            path,
                            &parsed.markdown,
                        ),
                    )]),
                },
                entries: BTreeMap::from([(id.to_owned(), state.clone())]),
            },
            &def,
        )
        .unwrap();
        let verify = |text: &str| {
            verify_source(
                &source::SourceSnapshot {
                    path: RelativePath::new(path).unwrap(),
                    bytes: text.as_bytes().to_vec(),
                },
                id,
                &state,
                &index,
            )
        };
        assert!(verify(doc).is_ok());
        for changed in [
            doc.replace("Old title", "New title"),
            format!("{doc}\n更正正文。\n"),
        ] {
            assert!(matches!(
                verify(&changed),
                Err(IndexStageError::SelectedSource {
                    issue: crate::stage::index_scope::SelectedSourceIssue::StaleIndex,
                    ..
                })
            ));
        }
    }
}
