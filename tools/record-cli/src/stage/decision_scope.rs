//! Decision source staging with conservative locator requirements.
//! Selected and known paths only; unsupported pending-only locators fail closed
//! rather than scanning unrelated blobs.
use super::{
    StageScope,
    index_scope::{
        IndexStageError, IndexStageResult, Phase, Preservation, acquire, decision_pending_basename,
        validate_scope,
    },
    publication::SourcePublication,
    reporting::StageReport,
    source_capture::{FileMode, SourceCapture, finish_updates},
};
use crate::{
    domains::decision::{DecisionState, Definition, parse_established},
    git::{self, ContentSnapshot, publish::PendingUpdate},
    index::ValidatedIndex,
    source::{self, RelativePath, Root},
    source_revision,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

mod discovery;
use discovery::{acquire_with_pending_locator, selected_source_paths};

struct DecisionPhase {
    base: Phase<DecisionState>,
    pending: ContentSnapshot,
    updates: Vec<PendingUpdate>,
}

/// Stage established Decision sources, optionally with the selected index.
/// This entry is deliberately conservative and is not a claim of complete CLI
/// compatibility; pending-only identities without a trusted locator fail closed.
pub fn stage_decisions(
    root: &Root,
    index_path: &RelativePath,
    selectors: &[String],
    scope: StageScope,
) -> Result<IndexStageResult, IndexStageError> {
    if scope == StageScope::Index || selectors.is_empty() {
        return Err(IndexStageError::Selection(
            "decision source stage requires all/domain and selectors".into(),
        ));
    }
    let domain = Definition;
    let (revision, head) = super::index_scope::capture_baseline(root, index_path, &domain)?;
    let before = prepare(root, index_path, selectors, scope, head.as_ref())?;
    validate_scope(index_path, before.pending.membership())?;
    let report = StageReport::for_sources(
        Preservation {
            root,
            revision: revision.as_deref(),
            index_path,
            namespace: "decisions",
        },
        scope,
        &before.pending,
        &before.updates,
    )?;
    let replaced = SourcePublication {
        root,
        pending: &before.pending,
        updates: &before.updates,
    }
    .publish()?;
    Ok(report.finish(before.base.selected, &before.pending, replaced))
}
fn prepare(
    root: &Root,
    index_path: &RelativePath,
    selectors: &[String],
    scope: StageScope,
    head: Option<&ValidatedIndex<DecisionState>>,
) -> Result<DecisionPhase, IndexStageError> {
    let base = acquire_with_pending_locator(root, index_path, selectors, scope, head)?;
    let ids: BTreeSet<&str> = base.selected.iter().map(String::as_str).collect();
    let (paths, selected_paths) = selected_source_paths(index_path, selectors, &base, head)?;
    let pending = base
        .pending
        .with_selected(root.path(), &selected_paths)
        .map_err(IndexStageError::Git)?;
    let updates = SourceCapture {
        root,
        index_path,
        workspace: &base.workspace,
        ids: &ids,
        paths: &paths,
        selected_paths: &selected_paths,
        pending: &pending,
        source_path: |state: &DecisionState| &state.source_path,
        verify: verify_source,
        identity: crate::domains::decision::id_from_markdown,
        mode: FileMode::Fixed,
    }
    .capture()?;
    let updates = finish_updates(scope, index_path, &base.target, updates);
    let phase = DecisionPhase {
        base,
        pending,
        updates,
    };
    Ok(phase)
}

/// Bind an observed source document to the selected validated index entry.
fn verify_source(
    source: &source::SourceSnapshot,
    id: &str,
    state: &DecisionState,
    workspace: &ValidatedIndex<DecisionState>,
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
            source_revision::Domain::Decision,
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
    use crate::stage::{IndexInputs, compose_index};

    fn observed(docs: &[(&str, &str, &str)]) -> ValidatedIndex<DecisionState> {
        let mut entries = BTreeMap::new();
        let mut revisions = BTreeMap::new();
        for &(id, path, body) in docs {
            entries.insert(
                id.into(),
                parse_established(body.as_bytes(), id, path).unwrap().state,
            );
            revisions.insert(
                id.into(),
                source_revision::fingerprint(source_revision::Domain::Decision, id, path, body),
            );
        }
        build_index(
            IndexV4 {
                schema_version: 4,
                namespace: Definition.namespace().into(),
                definition_version: Definition.definition_version(),
                metadata: serde_json::json!({}),
                source_revision: Revision {
                    metadata: source_revision::metadata_fingerprint(
                        source_revision::Domain::Decision,
                    ),
                    entries: revisions,
                },
                entries,
            },
            &Definition,
        )
        .unwrap()
    }

    const DOCUMENT: &str = include_str!("../../tests/fixtures/git-stage/documents/decision.md");

    #[test]
    fn staged_related_projection_uses_pending_predecessor_until_selected() {
        let predecessor = DOCUMENT
            .replace("240229-record", "240229-prior")
            .replace("status: active", "status: archived");
        let successor = DOCUMENT.replace(
            "relations: []",
            "relations:\n  - type: 修订\n    target: 240229-prior\n    summary: Reason",
        );
        let updated = predecessor.replace("Old title", "Edited predecessor");
        let index = |prior: &str| {
            observed(&[
                ("240229-record", "record.md", &successor),
                ("240229-prior", "archive/prior.md", prior),
            ])
        };
        let pending = index(&predecessor);
        let worktree = index(&updated);
        for (selected, expected) in [
            (vec!["240229-record".into()], "Old title"),
            (
                vec!["240229-record".into(), "240229-prior".into()],
                "Edited predecessor",
            ),
        ] {
            let bytes = compose_index(
                &Definition,
                StageScope::All,
                IndexInputs {
                    head: Some(&pending),
                    worktree: &worktree,
                    pending: Some(&pending),
                },
                &selected,
            )
            .unwrap()
            .unwrap();
            let result = crate::index::parse_index(&bytes, &Definition).unwrap();
            assert_eq!(result.index().entries["240229-prior"].title, expected);
        }
    }

    #[test]
    fn selected_workspace_source_rejects_wrong_identity_and_stale_projection() {
        use crate::stage::index_scope::SelectedSourceIssue;
        let id = "240229-record";
        let path = "record.md";
        let workspace = observed(&[(id, path, DOCUMENT)]);
        let state = &workspace.index().entries[id];
        let verify = |text: &str| {
            verify_source(
                &source::SourceSnapshot {
                    path: RelativePath::new(path).unwrap(),
                    bytes: text.as_bytes().to_vec(),
                },
                id,
                state,
                &workspace,
            )
        };
        assert!(verify(DOCUMENT).is_ok());
        assert!(matches!(
            verify(&DOCUMENT.replace(id, "240229-wrong")),
            Err(IndexStageError::SelectedSource {
                issue: SelectedSourceIssue::Invalid(_),
                ..
            })
        ));
        let changed_body = format!("{DOCUMENT}\n补充决策正文。\n");
        let parsed = parse_established(changed_body.as_bytes(), id, path).unwrap();
        assert_eq!(
            parsed.state, *state,
            "body-only edit must keep the projection"
        );
        for changed in [DOCUMENT.replace("Old title", "Changed title"), changed_body] {
            assert!(matches!(
                verify(&changed),
                Err(IndexStageError::SelectedSource {
                    issue: SelectedSourceIssue::StaleIndex,
                    ..
                })
            ));
        }
    }

    #[test]
    fn source_capture_does_not_replace_missing_or_unsafe_path_with_an_alternate() {
        use crate::stage::index_scope::SelectedSourceIssue;
        use std::fs;
        let dir = tempfile::tempdir().unwrap();
        let root = source::open_root(dir.path()).unwrap();
        let id = "240229-record";
        let path = PathBuf::from("expected.md");
        let spare = dir.path().join("same-id.md");
        fs::write(&spare, DOCUMENT).unwrap();
        let ids = BTreeSet::from([id]);
        let paths = BTreeMap::from([(path.clone(), BTreeSet::from([id.to_owned()]))]);
        let membership = git::PendingSnapshot { entries: vec![] };
        let pending = git::read_selected_from(root.path(), &[], membership).unwrap();
        let run = |workspace: &ValidatedIndex<DecisionState>| {
            SourceCapture {
                root: &root,
                index_path: &RelativePath::new("decision-index.json").unwrap(),
                workspace,
                ids: &ids,
                paths: &paths,
                selected_paths: std::slice::from_ref(&path),
                pending: &pending,
                source_path: |state| &state.source_path,
                verify: verify_source,
                identity: crate::domains::decision::id_from_markdown,
                mode: FileMode::Fixed,
            }
            .capture()
        };
        let indexed = observed(&[(id, "expected.md", DOCUMENT)]);
        assert!(matches!(
            run(&indexed),
            Err(IndexStageError::SelectedSource {
                issue: SelectedSourceIssue::Missing,
                ..
            })
        ));
        #[cfg(unix)]
        {
            let external = tempfile::tempdir().unwrap();
            let target = external.path().join("outside.md");
            fs::write(&target, DOCUMENT).unwrap();
            std::os::unix::fs::symlink(&target, dir.path().join(&path)).unwrap();
            assert!(matches!(run(&indexed), Err(IndexStageError::Source(_))));
            assert_eq!(fs::read(&target).unwrap(), DOCUMENT.as_bytes());
            fs::remove_file(dir.path().join(&path)).unwrap();
        }
        fs::write(dir.path().join(&path), DOCUMENT).unwrap();
        assert!(matches!(run(&observed(&[])),
            Err(IndexStageError::Selection(reason)) if reason == "obsolete selected path still exists"));
        assert_eq!(fs::read(spare).unwrap(), DOCUMENT.as_bytes());
    }
}
