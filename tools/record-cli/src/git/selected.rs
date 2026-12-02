use super::*;

/// Capture selected full payloads, leaving other member objects unopened. Missing paths
/// are represented by their absence while `paths` retains the requested set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentSnapshot {
    pub(super) membership: PendingSnapshot,
    pub(super) paths: Vec<PathBuf>,
    blobs: Vec<(PathBuf, Vec<u8>)>,
}

impl ContentSnapshot {
    pub fn membership(&self) -> &PendingSnapshot {
        &self.membership
    }
    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }
    pub fn blobs(&self) -> &[(PathBuf, Vec<u8>)] {
        &self.blobs
    }

    /// Add observations under the same captured membership, without reopening prior payloads.
    pub(crate) fn with_selected(
        &self,
        root: &std::path::Path,
        paths: &[PathBuf],
    ) -> Result<Self, GitError> {
        let mut expanded = self.paths.clone();
        expanded.extend_from_slice(paths);
        self.select_only(root, &expanded)
    }

    /// Reuse observations under the same membership, retaining only the requested paths.
    pub(crate) fn select_only(
        &self,
        root: &std::path::Path,
        paths: &[PathBuf],
    ) -> Result<Self, GitError> {
        let paths = selected_paths(paths)?;
        let extra: Vec<_> = paths
            .iter()
            .filter(|path| self.paths.binary_search(path).is_err())
            .cloned()
            .collect();
        let mut blobs = selected_payloads(root, &extra, &self.membership)?;
        blobs.extend(
            self.blobs
                .iter()
                .filter(|(path, _)| paths.binary_search(path).is_ok())
                .cloned(),
        );
        blobs.sort_by(|(path, _), (other, _)| path.cmp(other));
        Ok(Self {
            membership: self.membership.clone(),
            paths,
            blobs,
        })
    }
}

pub fn read_selected(
    root: &std::path::Path,
    paths: &[PathBuf],
) -> Result<ContentSnapshot, GitError> {
    let paths = selected_paths(paths)?;
    let membership = read_pending(root)?;
    capture(root, paths, membership)
}

/// Bind selected payloads to the pending membership already captured for this operation.
pub(crate) fn read_selected_from(
    root: &std::path::Path,
    paths: &[PathBuf],
    membership: PendingSnapshot,
) -> Result<ContentSnapshot, GitError> {
    capture(root, selected_paths(paths)?, membership)
}

fn selected_paths(paths: &[PathBuf]) -> Result<Vec<PathBuf>, GitError> {
    let mut paths = paths.to_vec();
    paths.sort();
    paths.dedup();
    for path in &paths {
        git_path(path)?;
    }
    Ok(paths)
}

fn capture(
    root: &std::path::Path,
    paths: Vec<PathBuf>,
    membership: PendingSnapshot,
) -> Result<ContentSnapshot, GitError> {
    let blobs = selected_payloads(root, &paths, &membership)?;
    Ok(ContentSnapshot {
        membership,
        paths,
        blobs,
    })
}

/// Read only selected blobs.
fn selected_payloads(
    root: &std::path::Path,
    paths: &[PathBuf],
    membership: &PendingSnapshot,
) -> Result<Vec<(PathBuf, Vec<u8>)>, GitError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut index: std::collections::BTreeMap<&std::path::Path, Vec<&PendingEntry>> =
        std::collections::BTreeMap::new();
    for entry in membership
        .entries
        .iter()
        .filter(|entry| paths.binary_search(&entry.path).is_ok())
    {
        index.entry(&entry.path).or_default().push(entry);
    }
    let mut selected = Vec::new();
    for path in paths {
        match index.get(path.as_path()).map(Vec::as_slice).unwrap_or(&[]) {
            [] => {}
            [entry] if entry.stage == 0 && matches!(entry.mode, 0o100644 | 0o100755 | 0o120000) => {
                selected.push((path, *entry))
            }
            _ => return selected_payloads_sequential(root, paths, &index),
        }
    }
    let objects = match read_blobs(
        root,
        &selected
            .iter()
            .map(|(_, e)| e.oid.clone())
            .collect::<Vec<_>>(),
    ) {
        Ok(objects) => objects,
        Err(error) => {
            selected_payloads_sequential(root, paths, &index)?;
            return Err(error);
        }
    };
    Ok(selected
        .into_iter()
        .map(|(path, entry)| (path.clone(), objects[&entry.oid].clone()))
        .collect())
}

/// Restore the original per-path failure order only on an unsuccessful batch.
fn selected_payloads_sequential(
    root: &std::path::Path,
    paths: &[PathBuf],
    index: &std::collections::BTreeMap<&std::path::Path, Vec<&PendingEntry>>,
) -> Result<Vec<(PathBuf, Vec<u8>)>, GitError> {
    let mut blobs = Vec::new();
    for path in paths {
        match index.get(path.as_path()).map(Vec::as_slice).unwrap_or(&[]) {
            [] => {}
            [entry] if entry.stage == 0 && matches!(entry.mode, 0o100644 | 0o100755 | 0o120000) => {
                if command(root, &["cat-file", "-t", &entry.oid], None)? != b"blob\n" {
                    return Err(GitError::InvalidOutput("pending object is not a blob"));
                }
                blobs.push((path.clone(), read_blob(root, &entry.oid)?));
            }
            _ => {
                return Err(GitError::InvalidOutput(
                    "selected pending entry is not a unique file",
                ));
            }
        }
    }
    Ok(blobs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extending_selection_reuses_observed_payload_and_records_absent_path() {
        let index = PathBuf::from("index.json");
        let absent = PathBuf::from("added.md");
        let before = ContentSnapshot {
            membership: PendingSnapshot {
                entries: vec![PendingEntry {
                    path: index.clone(),
                    mode: 0o100644,
                    oid: "a".repeat(40),
                    stage: 0,
                }],
            },
            paths: vec![index.clone()],
            blobs: vec![(index.clone(), b"captured index bytes".to_vec())],
        };
        let temp = tempfile::tempdir().unwrap();
        let expanded = before
            .with_selected(
                &temp.path().join("missing"),
                &[index.clone(), absent.clone()],
            )
            .unwrap();
        assert_eq!(expanded.membership(), before.membership());
        assert_eq!(expanded.paths(), &[absent.clone(), index]);
        assert_eq!(expanded.blobs(), before.blobs());
        let narrowed = expanded
            .select_only(&temp.path().join("missing"), std::slice::from_ref(&absent))
            .unwrap();
        assert_eq!(narrowed.membership(), before.membership());
        assert_eq!(narrowed.paths(), &[absent]);
        assert!(narrowed.blobs().is_empty());
    }
}
