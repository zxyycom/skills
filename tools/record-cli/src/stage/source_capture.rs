//! Capture and validate selected source documents against the phase's index and Git evidence.
use super::{
    StageScope,
    index_scope::{IndexStageError, Phase, SelectedSourceIssue},
};
use crate::{
    git::{self, ContentSnapshot, publish::PendingFile},
    index::ValidatedIndex,
    source::{self, ExpectedFile, RelativePath, Root},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
};

type Paths = BTreeMap<PathBuf, BTreeSet<String>>;
type Verify<S> =
    fn(&source::SourceSnapshot, &str, &S, &ValidatedIndex<S>) -> Result<(), IndexStageError>;
type Updates = BTreeMap<PathBuf, Option<PendingFile>>;

pub(super) enum FileMode {
    Fixed,
    Git(bool),
}

pub(super) struct SourceCapture<'a, S> {
    pub root: &'a Root,
    pub index_path: &'a RelativePath,
    pub workspace: &'a ValidatedIndex<S>,
    pub ids: &'a BTreeSet<&'a str>,
    pub paths: &'a Paths,
    pub selected_paths: &'a [PathBuf],
    pub pending: &'a ContentSnapshot,
    pub source_path: fn(&S) -> &str,
    pub verify: Verify<S>,
    pub identity: fn(&str) -> Option<String>,
    pub mode: FileMode,
}

pub(super) fn path_in_domain(
    index_path: &Path,
    source_path: &str,
) -> Result<PathBuf, IndexStageError> {
    let rel = index_path
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join(source_path);
    RelativePath::new(&rel).map_err(IndexStageError::Source)?;
    Ok(rel)
}

impl<S> SourceCapture<'_, S> {
    pub fn capture(&self) -> Result<Updates, IndexStageError> {
        let mut owners = HashMap::new();
        for (id, state) in &self.workspace.index().entries {
            if self.ids.contains(id.as_str()) {
                let path = path_in_domain(self.index_path.as_path(), (self.source_path)(state))?;
                owners.insert(path, (id.as_str(), state));
            }
        }
        let blobs: HashMap<_, _> = self
            .pending
            .blobs()
            .iter()
            .map(|(path, bytes)| (path.as_path(), bytes.as_slice()))
            .collect();
        let mut updates = Updates::new();
        for path in self.selected_paths {
            let update = self.capture_one(
                path,
                owners.get(path).copied(),
                blobs.get(path.as_path()).copied(),
            )?;
            updates.insert(path.clone(), update);
        }
        Ok(updates)
    }

    fn capture_one(
        &self,
        path: &Path,
        owner: Option<(&str, &S)>,
        pending_blob: Option<&[u8]>,
    ) -> Result<Option<PendingFile>, IndexStageError> {
        let relative = RelativePath::new(path).map_err(IndexStageError::Source)?;
        let snapshot = source::capture(self.root, &relative).map_err(IndexStageError::Source)?;
        let update = match (owner, &snapshot) {
            (Some((id, state)), ExpectedFile::Present(source)) => {
                Some(self.project_source(source, id, state)?)
            }
            (None, ExpectedFile::Missing) => None,
            (Some((id, _)), ExpectedFile::Missing) => {
                return Err(IndexStageError::SelectedSource {
                    id: id.to_owned(),
                    path: path.to_owned(),
                    issue: SelectedSourceIssue::Missing,
                });
            }
            (None, ExpectedFile::Present(_)) => {
                return Err(IndexStageError::Selection(
                    "obsolete selected path still exists".into(),
                ));
            }
        };
        self.verify_pending_identity(path, pending_blob)?;
        Ok(update)
    }

    /// Verify the indexed document and derive its staged file representation.
    fn project_source(
        &self,
        source: &source::SourceSnapshot,
        id: &str,
        state: &S,
    ) -> Result<PendingFile, IndexStageError> {
        (self.verify)(source, id, state, self.workspace)?;
        let mode = match self.mode {
            FileMode::Fixed => 0o100644,
            FileMode::Git(file_mode) => {
                git::workspace_file_mode(self.root, source, self.pending.membership(), file_mode)
                    .map_err(IndexStageError::Git)?
            }
        };
        Ok(PendingFile {
            mode,
            bytes: source.bytes.clone(),
        })
    }

    fn verify_pending_identity(
        &self,
        path: &Path,
        pending_blob: Option<&[u8]>,
    ) -> Result<(), IndexStageError> {
        validate_pending_identity(
            path,
            pending_blob,
            self.paths.get(path).ok_or_else(|| {
                IndexStageError::Selection(format!(
                    "selected path lacks an owner: {}",
                    path.display()
                ))
            })?,
            self.ids,
            self.identity,
        )
    }
}

fn validate_pending_identity(
    path: &Path,
    pending_blob: Option<&[u8]>,
    owners: &BTreeSet<String>,
    selected: &BTreeSet<&str>,
    identity: fn(&str) -> Option<String>,
) -> Result<(), IndexStageError> {
    let Some(bytes) = pending_blob else {
        return Ok(());
    };
    let invalid = |reason: &str| IndexStageError::PendingSourceInvalid {
        path: path.to_owned(),
        reason: reason.into(),
    };
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("pending source is not UTF-8"))?;
    let id = identity(text).ok_or_else(|| invalid("pending source lacks identity"))?;
    if !owners.contains(&id) || !selected.contains(id.as_str()) {
        return Err(IndexStageError::SelectedSource {
            id,
            path: path.to_owned(),
            issue: SelectedSourceIssue::PendingIdentityMismatch,
        });
    }
    Ok(())
}

/// Map every indexed source path to its observed owners across the fixed snapshots.
pub(super) fn source_owners<S>(
    index_path: &RelativePath,
    head: Option<&ValidatedIndex<S>>,
    phase: &Phase<S>,
    source_path: fn(&S) -> &str,
) -> Result<Paths, IndexStageError> {
    let mut paths = Paths::new();
    for index in head
        .into_iter()
        .chain(phase.pending_index.as_ref())
        .chain(std::iter::once(&phase.workspace))
    {
        for (id, state) in &index.index().entries {
            let path = path_in_domain(index_path.as_path(), source_path(state))?;
            paths.entry(path).or_default().insert(id.clone());
        }
    }
    Ok(paths)
}

/// A selected path cannot also be owned by an unselected identity.
pub(super) fn selected_owned_paths(
    paths: &Paths,
    ids: &BTreeSet<&str>,
) -> Result<Vec<PathBuf>, IndexStageError> {
    let mut selected = Vec::new();
    for (path, owners) in paths {
        if owners.iter().any(|id| ids.contains(id.as_str())) {
            if owners.iter().any(|id| !ids.contains(id.as_str())) {
                return Err(IndexStageError::Selection(
                    "selected path is owned by an unselected ID".into(),
                ));
            }
            selected.push(path.clone());
        }
    }
    Ok(selected)
}

/// Complete a source-stage update batch, adding the index only for all scope.
pub(super) fn finish_updates(
    scope: StageScope,
    index_path: &RelativePath,
    target: &[u8],
    mut updates: Updates,
) -> Vec<crate::git::publish::PendingUpdate> {
    if scope == StageScope::All {
        updates.insert(
            index_path.as_path().to_owned(),
            Some(PendingFile {
                mode: 0o100644,
                bytes: target.to_vec(),
            }),
        );
    }
    updates
        .into_iter()
        .map(|(path, file)| crate::git::publish::PendingUpdate { path, file })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locator_payload_must_belong_to_a_selected_owner_of_that_path() {
        let path = Path::new("previous.md");
        let owners = BTreeSet::from(["240229-record".into(), "240229-unselected".into()]);
        let selected = BTreeSet::from(["240229-record", "240229-other"]);
        let run = |bytes: &[u8]| {
            validate_pending_identity(
                path,
                Some(bytes),
                &owners,
                &selected,
                crate::domains::decision::id_from_markdown,
            )
        };
        assert!(run(b"---\nid: 240229-record\n---\n").is_ok());
        for bad in [
            b"---\nid: 240229-unselected\n---\n".as_slice(),
            b"---\nid: 240229-other\n---\n",
        ] {
            assert!(matches!(
                run(bad),
                Err(IndexStageError::SelectedSource {
                    issue: crate::stage::index_scope::SelectedSourceIssue::PendingIdentityMismatch,
                    ..
                })
            ));
        }
        assert!(matches!(
            run(b"invalid body"),
            Err(IndexStageError::PendingSourceInvalid { .. })
        ));
    }
}
