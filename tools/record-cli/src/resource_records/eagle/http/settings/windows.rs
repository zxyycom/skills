//! Reject reparse points and verify the owner/DACL on the same handles used for settings discovery.

mod acl;

use super::Settings;
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_primitives::fs::_WindowsByHandle;
use cap_std::{
    ambient_authority,
    fs::{Dir, Metadata, OpenOptions},
};
use std::{
    io::Read,
    path::{Component, Path, PathBuf},
};

const MAX_SETTINGS: u64 = 64 * 1024;
const SETTINGS: &str = "settings.json";

pub(super) fn read_settings(directory: &Path) -> Result<Settings, String> {
    let directory = open_directory(directory)?;
    let file = open_settings(&directory)?;
    let mut bytes = Vec::new();
    file.take(MAX_SETTINGS + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() as u64 > MAX_SETTINGS {
        return Err("original settings exceed 64 KiB".into());
    }
    Settings::parse(&bytes)
}

fn open_settings(directory: &Dir) -> Result<std::fs::File, String> {
    let meta = directory.symlink_metadata(SETTINGS).map_err(io_error)?;
    if !meta.is_file() || reparse(&meta) {
        return Err("original settings must be a regular non-reparse file".into());
    }
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let file = directory.open_with(SETTINGS, &options).map_err(io_error)?;
    let meta = file.metadata().map_err(io_error)?;
    if !meta.is_file() || reparse(&meta) || _WindowsByHandle::number_of_links(&meta) != Some(1) {
        return Err("original settings must be a regular single-link file".into());
    }
    let file = file.into_std();
    acl::check(&file)?;
    Ok(file)
}

fn open_directory(path: &Path) -> Result<Dir, String> {
    let mut root = PathBuf::new();
    let mut parts = path.components().peekable();
    while parts
        .peek()
        .is_some_and(|p| matches!(p, Component::Prefix(_) | Component::RootDir))
    {
        root.push(parts.next().expect("peeked").as_os_str());
    }
    let mut directory = Dir::open_ambient_dir(root, ambient_authority()).map_err(io_error)?;
    for name in parts {
        directory = directory
            .open_dir_nofollow(name.as_os_str())
            .map_err(io_error)?;
        if reparse(&directory.dir_metadata().map_err(io_error)?) {
            return Err("original settings directory traverses a reparse point".into());
        }
    }
    let handle = directory.into_std_file();
    acl::check(&handle)?;
    Ok(Dir::from_std_file(handle))
}

fn reparse(metadata: &Metadata) -> bool {
    metadata.file_attributes() & 0x0400 != 0
}

fn io_error(error: std::io::Error) -> String {
    format!("cannot read original settings: {error}")
}
