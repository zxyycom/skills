//! Capture stage index observations and derive the selected projection.
use super::pending::{PendingIndex, capture_pending_index};
use super::*;
use crate::source::ExpectedFile;

#[derive(Clone, Copy)]
pub(in crate::stage) struct Acquisition<'a, F> {
    pub selectors: &'a [String],
    pub name: F,
    pub scope: StageScope,
    pub extra_ids: &'a [String],
    pub pending: Option<&'a ContentSnapshot>,
}

struct ObservedIndexes<S> {
    worktree: ValidatedIndex<S>,
    pending: ContentSnapshot,
    pending_index: Option<ValidatedIndex<S>>,
}
pub(in crate::stage) fn acquire<D, F>(
    root: &Root,
    index_path: &RelativePath,
    domain: &D,
    baseline: Option<&ValidatedIndex<D::State>>,
    request: Acquisition<'_, F>,
) -> Result<Phase<D::State>, IndexStageError>
where
    D: DomainDefinition,
    D::State: Clone,
    F: Fn(&D::State) -> &str + Copy,
{
    let observed = capture_indexes(root, index_path, domain, request.scope, request.pending)?;
    let (selected, target) = selected_projection(index_path, domain, baseline, &observed, request)?;
    Ok(Phase {
        workspace: observed.worktree,
        pending: observed.pending,
        pending_index: observed.pending_index,
        selected,
        target,
    })
}

/// Capture both independent workspace and pending-index observations.
fn capture_indexes<D: DomainDefinition>(
    root: &Root,
    index_path: &RelativePath,
    domain: &D,
    scope: StageScope,
    pending_input: Option<&ContentSnapshot>,
) -> Result<ObservedIndexes<D::State>, IndexStageError> {
    let worktree = capture_workspace_index(root, index_path, domain)?;
    let PendingIndex {
        pending,
        pending_index,
    } = capture_pending_index(root, index_path, domain, scope, pending_input)?;
    Ok(ObservedIndexes {
        worktree,
        pending,
        pending_index,
    })
}

/// Resolve selected identities across snapshots, then compose their target index.
fn selected_projection<D, F>(
    index_path: &RelativePath,
    domain: &D,
    baseline: Option<&ValidatedIndex<D::State>>,
    observed: &ObservedIndexes<D::State>,
    request: Acquisition<'_, F>,
) -> Result<(Vec<String>, Vec<u8>), IndexStageError>
where
    D: DomainDefinition,
    D::State: Clone,
    F: Fn(&D::State) -> &str + Copy,
{
    let Acquisition {
        selectors,
        name,
        scope,
        extra_ids,
        pending: _,
    } = request;
    let selected = selection::Selection {
        namespace: domain.namespace(),
        index_path,
        pending: observed.pending.membership(),
        indexes: [
            baseline,
            Some(&observed.worktree),
            observed.pending_index.as_ref(),
        ],
        selectors,
        extra_ids,
        scope,
        name,
    }
    .resolve()?;
    let target = compose_index(
        domain,
        scope,
        IndexInputs {
            head: baseline,
            worktree: &observed.worktree,
            pending: observed.pending_index.as_ref(),
        },
        &selected,
    )
    .map_err(IndexStageError::Index)?
    .unwrap_or_default();
    Ok((selected, target))
}

/// Capture and validate the workspace index before resolving stage selectors.
fn capture_workspace_index<D: DomainDefinition>(
    root: &Root,
    index_path: &RelativePath,
    domain: &D,
) -> Result<ValidatedIndex<D::State>, IndexStageError> {
    let workspace = source::capture(root, index_path).map_err(IndexStageError::Source)?;
    let bytes = match &workspace {
        ExpectedFile::Present(snapshot) => &snapshot.bytes,
        ExpectedFile::Missing => {
            return Err(IndexStageError::Selection("workspace index missing".into()));
        }
    };
    checked_index(bytes, domain)
}
