//! Verify a source through directory-relative, no-follow handles before it is
//! read, then hand adapters a private, byte-verified copy under the same name.
use super::{super::byte_copy::digest_copy, Source};
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, File, Metadata, OpenOptions};
use sha2::{Digest, Sha256};
use std::{
    io,
    path::{Component, Path, PathBuf},
    rc::Rc,
};

#[derive(Clone)]
pub(super) struct SourceRoot(Rc<Root>);

struct Root {
    path: PathBuf,
    directory: Dir,
    identity: Identity,
}

pub(super) struct ApprovedSource {
    root: SourceRoot,
    relative: PathBuf,
    description: Source,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Identity {
    volume: u64,
    file: u64,
}

pub(super) struct StagedSource {
    _directory: tempfile::TempDir,
    pub(super) source: Source,
}

impl SourceRoot {
    pub(super) fn open(path: &Path) -> Result<Self, String> {
        let (directory, normalized) = walk_root(path)?;
        let identity = directory_id(&directory)?;
        let path = normalized.canonicalize().map_err(|e| e.to_string())?;
        let this = Self(Rc::new(Root {
            path,
            directory,
            identity,
        }));
        this.check_binding()?;
        Ok(this)
    }

    pub(super) fn approve(
        &self,
        relative: &Path,
        expected: Option<&str>,
        library: Option<&Path>,
    ) -> Result<ApprovedSource, String> {
        let mut original = open_source(&self.0.directory, relative)?;
        let path = self
            .0
            .path
            .join(relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(&self.0.path)
            || library.is_some_and(|root| {
                crate::resource_records::eagle::write::local_index::within_library(&path, root)
            })
        {
            return Err("registration source must be beneath the physical path_root and outside the target library".into());
        }
        self.check_binding()?;
        let sha256 = digest(&mut original)?;
        self.check_binding()?;
        if expected.is_some_and(|expected| expected != sha256) {
            return Err(format!(
                "expected_sha256 mismatch for {}: observed {sha256}",
                path.display()
            ));
        }
        Ok(ApprovedSource {
            root: self.clone(),
            relative: relative.into(),
            description: Source { path, sha256 },
        })
    }

    pub(super) fn read_body(
        &self,
        relative: &Path,
        library: Option<&Path>,
    ) -> Result<String, String> {
        use io::Read;
        let mut file = open_source(&self.0.directory, relative)?;
        let path = self
            .0
            .path
            .join(relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(&self.0.path)
            || library.is_some_and(|root| {
                crate::resource_records::eagle::write::local_index::within_library(&path, root)
            })
        {
            return Err(
                "body_file must be beneath path_root and outside the target library".into(),
            );
        }
        self.check_binding()?;
        let mut text = String::new();
        // Use the index byte budget, not a byte approximation of the 1000-code-point rule.
        const MAX_BYTES: u64 = 128 * 1024 * 1024;
        file.by_ref()
            .take(MAX_BYTES + 1)
            .read_to_string(&mut text)
            .map_err(|e| format!("read UTF-8 body_file: {e}"))?;
        if text.len() as u64 > MAX_BYTES {
            return Err("body_file exceeds the local index size limit".into());
        }
        self.check_binding()?;
        Ok(text)
    }

    fn check_binding(&self) -> Result<Dir, String> {
        let (current, _) = walk_root(&self.0.path)?;
        if directory_id(&current)? != self.0.identity {
            return Err("registration path_root changed identity".into());
        }
        Ok(current)
    }
}

impl ApprovedSource {
    pub(super) fn description(&self) -> &Source {
        &self.description
    }

    pub(super) fn recheck(&self) -> Result<(), String> {
        // Once staged, imports consume the approved byte copy, not the source pathname.
        self.root.check_binding().map(drop)
    }

    pub(super) fn stage(&self, staging_root: &Path) -> Result<StagedSource, String> {
        let mut input = open_source(&self.root.check_binding()?, &self.relative)?;
        let directory = tempfile::Builder::new()
            .prefix("batch-source-")
            .tempdir_in(staging_root)
            .map_err(|e| format!("create private registration stage: {e}"))?;
        let name = self
            .description
            .path
            .file_name()
            .ok_or("registration source must have a filename")?;
        let path = directory.path().join(name);
        copy_verified(&mut input, &path, &self.description.sha256)?;
        self.recheck()?;
        Ok(StagedSource {
            _directory: directory,
            source: Source {
                path,
                sha256: self.description.sha256.clone(),
            },
        })
    }
}

fn copy_verified(input: &mut File, path: &Path, expected: &str) -> Result<(), String> {
    let mut out = std::fs::File::options()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("open private registration stage: {e}"))?;
    let actual =
        digest_copy(input, &mut out).map_err(|e| format!("stage registration source: {e}"))?;
    if actual != expected {
        return Err("registration source bytes changed since preflight".into());
    }
    Ok(())
}

fn walk_root(path: &Path) -> Result<(Dir, PathBuf), String> {
    if !path.is_absolute() {
        return Err("expected absolute source directory".into());
    }
    let mut parts = path.components().peekable();
    let mut physical = PathBuf::new();
    while parts
        .peek()
        .is_some_and(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
    {
        physical.push(parts.next().expect("peeked").as_os_str());
    }
    let anchor = Dir::open_ambient_dir(&physical, cap_std::ambient_authority())
        .map_err(|e| e.to_string())?;
    let mut directories = vec![anchor];
    for component in parts {
        match component {
            Component::Normal(name) => {
                let current = directories.last().expect("anchor remains open");
                directories.push(child_dir(current, name)?);
                physical.push(name);
            }
            Component::ParentDir if directories.len() > 1 => {
                directories.pop();
                physical.pop();
            }
            Component::CurDir | Component::ParentDir => {}
            _ => return Err("invalid source directory component".into()),
        }
    }
    Ok((directories.pop().expect("anchor remains open"), physical))
}

fn child_dir(dir: &Dir, name: &std::ffi::OsStr) -> Result<Dir, String> {
    let child = dir.open_dir_nofollow(name).map_err(|e| {
        format!(
            "unsafe source directory component {}: {e}",
            name.to_string_lossy()
        )
    })?;
    directory_id(&child)?;
    Ok(child)
}

fn directory_id(dir: &Dir) -> Result<Identity, String> {
    let metadata = dir.dir_metadata().map_err(|e| e.to_string())?;
    if !metadata.is_dir() || is_link(&metadata) {
        return Err("source directory is a link or reparse point".into());
    }
    identity(&metadata).ok_or_else(|| "source directory has no stable file identity".into())
}

fn open_source(root: &Dir, relative: &Path) -> Result<File, String> {
    let parent = relative
        .parent()
        .ok_or("expected a path beneath path_root")?;
    let name = relative
        .file_name()
        .ok_or("expected a registration filename")?;
    let directory = source_parent(root, parent)?;
    open_regular(&directory, name).map_err(|e| format!("source {}: {e}", relative.display()))
}

fn source_parent(root: &Dir, parent: &Path) -> Result<Dir, String> {
    let mut directory = root.try_clone().map_err(|e| e.to_string())?;
    for component in parent.components() {
        match component {
            Component::Normal(dir) => directory = child_dir(&directory, dir)?,
            Component::CurDir => {}
            _ => return Err("registration source escapes path_root".into()),
        }
    }
    Ok(directory)
}

fn open_regular(directory: &Dir, name: &std::ffi::OsStr) -> Result<File, String> {
    let metadata = directory
        .symlink_metadata(name)
        .map_err(|e| e.to_string())?;
    if !metadata.is_file() || is_link(&metadata) {
        return Err("registration source must be a regular, unlinked file".into());
    }
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let file = directory
        .open_with(name, &options)
        .map_err(|e| format!("open registration source: {e}"))?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file() || is_link(&metadata) || !single_link(&metadata) {
        return Err("registration source must be a regular, unlinked file".into());
    }
    Ok(file)
}

#[cfg(unix)]
fn identity(meta: &Metadata) -> Option<Identity> {
    use cap_std::fs::MetadataExt;
    Some(Identity {
        volume: meta.dev(),
        file: meta.ino(),
    })
}

#[cfg(windows)]
fn identity(meta: &Metadata) -> Option<Identity> {
    use cap_primitives::fs::_WindowsByHandle;
    Some(Identity {
        volume: u64::from(meta.volume_serial_number()?),
        file: meta.file_index()?,
    })
}

#[cfg(unix)]
fn single_link(meta: &Metadata) -> bool {
    use cap_std::fs::MetadataExt;
    meta.nlink() == 1
}

#[cfg(windows)]
fn single_link(meta: &Metadata) -> bool {
    use cap_primitives::fs::_WindowsByHandle;
    meta.number_of_links() == Some(1)
}

#[cfg(windows)]
fn is_link(meta: &Metadata) -> bool {
    use cap_std::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT
}

#[cfg(unix)]
fn is_link(meta: &Metadata) -> bool {
    meta.is_symlink()
}

fn digest(file: &mut impl io::Read) -> Result<String, String> {
    let mut hash = Sha256::new();
    io::copy(file, &mut hash).map_err(|e| format!("read registration source: {e}"))?;
    Ok(format!("{:x}", hash.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn staging_uses_approved_bytes_not_the_file_identity() {
        let work = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let relative = Path::new("original.bin");
        let source = work.path().join(relative);
        let replacement = work.path().join("replacement.bin");
        fs::write(&source, b"approved").unwrap();
        let root = SourceRoot::open(work.path()).unwrap();
        let approved = root.approve(relative, None, None).unwrap();

        fs::rename(&source, &replacement).unwrap();
        fs::write(&source, b"approved").unwrap();
        let staged = approved.stage(staging.path()).unwrap();
        fs::write(&source, b"changed").unwrap();
        assert_eq!(fs::read(&staged.source.path).unwrap(), b"approved");
        assert_eq!(staged.source.sha256, approved.description().sha256);
        assert!(
            approved
                .stage(staging.path())
                .err()
                .unwrap()
                .contains("bytes changed")
        );
        assert_eq!(fs::read_dir(staging.path()).unwrap().count(), 1);
    }
}
