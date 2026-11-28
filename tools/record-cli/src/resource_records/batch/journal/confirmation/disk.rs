use super::super::Recovery;
use super::{Scope, replay};
use crate::resource_records::batch::registration::{Identity, file_id, walk_root};
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::OpenOptions;
use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

impl Recovery {
    pub(super) fn confirmation_path(&self, supplied: &Path) -> Result<PathBuf, String> {
        let parent = supplied
            .parent()
            .ok_or("missing journal parent directory")?;
        if super::super::physical_dir(parent, "journal parent directory")? != self.dir {
            return Err("journal must be directly in the bound recovery directory".into());
        }
        let filename = supplied
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("invalid journal file name")?;
        if !filename.starts_with(&self.prefix) || !filename.ends_with(".jsonl") {
            return Err("journal does not belong to the bound library".into());
        }
        self.existing_journal_path(&self.dir.join(filename))
    }

    fn existing_journal_path(&self, path: &Path) -> Result<PathBuf, String> {
        let meta = path
            .symlink_metadata()
            .map_err(|e| format!("inspect journal: {e}"))?;
        if !meta.is_file() || super::super::is_link(&meta) {
            return Err("journal must be an unaliased regular file".into());
        }
        let physical = path
            .canonicalize()
            .map_err(|e| format!("resolve journal: {e}"))?;
        if physical.parent() != Some(self.dir.as_path()) {
            return Err("resolved journal leaves the bound recovery directory".into());
        }
        Ok(physical)
    }

    pub(super) fn require_no_writer(&self) -> Result<(), String> {
        if self.is_locked()? {
            return Err("writer lock exists; confirmation refused".into());
        }
        Ok(())
    }
}

pub(in crate::resource_records::batch::journal) fn open_file(
    path: &Path,
    writable: bool,
) -> Result<(File, Identity), String> {
    let parent = path.parent().ok_or("missing journal parent directory")?;
    let name = path.file_name().ok_or("missing journal file name")?;
    let (directory, _) = walk_root(parent)?;
    let marker = directory
        .symlink_metadata(name)
        .map_err(|e| format!("inspect bound journal path: {e}"))?;
    if !marker.is_file() {
        return Err("journal must be an unaliased regular file".into());
    }
    let mut options = OpenOptions::new();
    options
        .read(true)
        .write(writable)
        .follow(FollowSymlinks::No);
    let file = directory
        .open_with(name, &options)
        .map_err(|e| format!("open bound journal: {e}"))?;
    let meta = file
        .metadata()
        .map_err(|e| format!("inspect bound journal: {e}"))?;
    let identity = file_id(&meta).map_err(|_| "journal must be an unaliased regular file")?;
    Ok((file.into_std(), identity))
}

pub(super) fn parse(file: &mut File, scope: &Scope<'_>) -> Result<replay::Snapshot, String> {
    let mut reader = BufReader::new(file);
    replay::parse(&mut reader, scope.recovery, scope.path)
}
