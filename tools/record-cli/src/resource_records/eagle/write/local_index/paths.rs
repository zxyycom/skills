use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, OpenOptions};
use std::{
    fs::File,
    io,
    path::{Component, Path, PathBuf},
};

pub(super) fn absolute(path: &Path, label: &str) -> Result<PathBuf, String> {
    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return Err(format!(
            "{label} must be an absolute path without parent traversal"
        ));
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        if !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
            || path
                .components()
                .any(|part| matches!(part, Component::Normal(s) if unsafe_windows_component(s)))
        {
            return Err(format!("{label} must be an unambiguous local drive path"));
        }
    }
    Ok(path.components().collect())
}

#[cfg(windows)]
fn unsafe_windows_component(name: &std::ffi::OsStr) -> bool {
    let Some(name) = name.to_str() else {
        return true;
    };
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    name.contains([':', '~', '*', '?', '"', '<', '>', '|'])
        || name.ends_with(['.', ' '])
        || name.chars().any(char::is_control)
        || matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        || ["COM", "LPT"].iter().any(|prefix| {
            base.strip_prefix(prefix).is_some_and(|suffix| {
                matches!(
                    suffix,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
}

pub(super) fn outside_directory(directory: &Path, library: &Path) -> Result<PathBuf, String> {
    let check = |dir: &Path| {
        if under(dir, library) {
            Err("Eagle local index must be outside the target library".to_owned())
        } else {
            Ok(())
        }
    };
    check(directory)?;
    open_directory(directory)?;
    let directory = directory.canonicalize().map_err(path_error)?;
    check(&directory)?;
    Ok(directory)
}

pub(in crate::resource_records) fn under(candidate: &Path, boundary: &Path) -> bool {
    #[cfg(windows)]
    {
        let normalize = |p: &Path| {
            let path = p.to_string_lossy().replace('/', "\\").to_lowercase();
            PathBuf::from(path.strip_prefix(r"\\?\").unwrap_or(&path))
        };
        normalize(candidate).starts_with(normalize(boundary))
    }
    #[cfg(unix)]
    candidate.starts_with(boundary)
}

fn open_directory(path: &Path) -> Result<Dir, String> {
    let mut root = PathBuf::new();
    let mut parts = path.components().peekable();
    while parts
        .peek()
        .is_some_and(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
    {
        root.push(parts.next().expect("peeked").as_os_str());
    }
    let mut dir = Dir::open_ambient_dir(root, cap_std::ambient_authority()).map_err(path_error)?;
    for part in parts {
        dir = dir
            .open_dir_nofollow(part.as_os_str())
            .map_err(path_error)?;
        if linked(&dir.dir_metadata().map_err(path_error)?) {
            return Err("Eagle local index directory traverses a reparse point".into());
        }
    }
    Ok(dir)
}

pub(super) fn open_regular(path: &Path, create_lock: bool) -> Result<Option<File>, String> {
    let dir = open_directory(path.parent().ok_or("Eagle local file has no directory")?)?;
    let name = path.file_name().ok_or("Eagle local file has no name")?;
    if !check_existing(&dir, name)? && !create_lock {
        return Ok(None);
    }
    open_checked_entry(&dir, name, create_lock)
}

fn open_checked_entry(
    dir: &Dir,
    name: &std::ffi::OsStr,
    create_lock: bool,
) -> Result<Option<File>, String> {
    let mut options = OpenOptions::new();
    options
        .read(true)
        .write(create_lock)
        .create(create_lock)
        .follow(FollowSymlinks::No);
    let file = match dir.open_with(name, &options) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound && !create_lock => return Ok(None),
        Err(e) => return Err(path_error(e)),
    };
    check_opened(&file)?;
    Ok(Some(file.into_std()))
}

fn check_opened(file: &cap_std::fs::File) -> Result<(), String> {
    let meta = file.metadata().map_err(path_error)?;
    if !meta.is_file() || linked(&meta) || !single_link(&meta) {
        return Err("Eagle local file must be regular and unlinked".into());
    }
    Ok(())
}

fn check_existing(dir: &Dir, name: &std::ffi::OsStr) -> Result<bool, String> {
    match dir.symlink_metadata(name) {
        Ok(meta) if !meta.is_file() || linked(&meta) => {
            Err("Eagle local file must be regular and unlinked".into())
        }
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(path_error(e)),
    }
}

fn path_error(e: io::Error) -> String {
    format!("Eagle local index path: {e}")
}

#[cfg(windows)]
fn linked(meta: &cap_std::fs::Metadata) -> bool {
    use cap_std::fs::MetadataExt;
    meta.file_attributes() & 0x0400 != 0
}

#[cfg(unix)]
fn linked(meta: &cap_std::fs::Metadata) -> bool {
    meta.is_symlink()
}

#[cfg(windows)]
fn single_link(meta: &cap_std::fs::Metadata) -> bool {
    use cap_primitives::fs::_WindowsByHandle;
    meta.number_of_links() == Some(1)
}

#[cfg(unix)]
fn single_link(meta: &cap_std::fs::Metadata) -> bool {
    use cap_std::fs::MetadataExt;
    meta.nlink() == 1
}
