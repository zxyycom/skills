use crate::{
    resource_records::projection::{ExactRef, MemberTarget, Object, ReadAdapter, Snapshot},
    source::{self, RelativePath},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

pub(super) fn run(
    adapter: &dyn ReadAdapter,
    snapshot: &Snapshot,
    target: &str,
    cache: &Path,
    library_dir: &Path,
) -> Result<Value, String> {
    let reference = ExactRef::parse(target)?;
    let object = resolve(adapter, snapshot, reference)?;
    let (path, hit) = cache_object(adapter, snapshot, object, cache, library_dir)?;
    Ok(json!({
        "ref":target, "path":path, "sha256":object.sha256,
        "cacheStatus":if hit {"hit"} else {"miss"}, "hit":hit
    }))
}

fn cache_object(
    adapter: &dyn ReadAdapter,
    snapshot: &Snapshot,
    object: &Object,
    cache: &Path,
    library_dir: &Path,
) -> Result<(PathBuf, bool), String> {
    let cache = local_path(cache)?;
    if overlaps(&cache, library_dir) {
        return Err("fetch cache must be disjoint from the resource library directory".into());
    }
    prepare_directory(&cache, true)?;
    let root = source::open_root(&cache).map_err(|e| e.to_string())?;
    let name = format!("resource-records-{}", object.sha256);
    let path = cache.join(&name);
    let hit = if existing(&path) {
        verify_cache(&root, &name, &object.sha256)?;
        true
    } else {
        populate(adapter, snapshot, object, &root, &name)?
    };
    Ok((path, hit))
}

fn resolve<'a>(
    adapter: &dyn ReadAdapter,
    snapshot: &'a Snapshot,
    mut reference: ExactRef<'a>,
) -> Result<&'a Object, String> {
    let mut visited = HashSet::new();
    let mut expected_digests = Vec::new();
    let object = loop {
        if !visited.insert(reference.to_string()) {
            return Err("pack alias cycle".into());
        }
        adapter.verify_fetch(snapshot, reference.resource)?;
        let (version, member) = reference.locate(snapshot)?;
        match member.map(|m| &m.target) {
            None => break version.file.as_ref().ok_or("no single-file original: select an exact member of a multi-file version or pack; logical entries cannot be fetched")?,
            Some(MemberTarget::Object(object)) => break object,
            Some(MemberTarget::Alias { reference: target, sha256 }) => {
                expected_digests.extend(sha256.iter());
                reference = ExactRef::parse(target)?;
            }
        }
    };
    validate_object(object, &expected_digests)?;
    Ok(object)
}

fn validate_object(object: &Object, expected_digests: &[&String]) -> Result<(), String> {
    if expected_digests
        .iter()
        .any(|digest| *digest != &object.sha256)
    {
        return Err("pack member fingerprint does not match the target revision".into());
    }
    if object.locator.is_empty() || !valid_digest(&object.sha256) {
        return Err("no locally retrievable original with a registered SHA-256".into());
    }
    Ok(())
}

fn valid_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn existing(path: &Path) -> bool {
    !matches!(fs::symlink_metadata(path), Err(ref error) if error.kind() == io::ErrorKind::NotFound)
}

fn verify_cache(root: &source::Root, name: &str, sha256: &str) -> Result<(), String> {
    let relative = RelativePath::new(name).map_err(|e| e.to_string())?;
    let file = source::open_resource_file(root, &relative)
        .map_err(|e| format!("unsafe or unreadable cache file: {e}"))?;
    let mut file = cap_std::fs::File::from_std(file);
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !single_link(&metadata) {
        return Err(
            "cache file must have exactly one link; refusing a possible original alias".into(),
        );
    }
    let actual = digest_copy(&mut file, &mut io::sink()).map_err(|e| e.to_string())?;
    if actual != sha256 {
        return Err("cache SHA-256 mismatch; existing copy was not overwritten".into());
    }
    Ok(())
}

fn single_link(metadata: &cap_std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use cap_primitives::fs::_WindowsByHandle;
        _WindowsByHandle::number_of_links(metadata) == Some(1)
    }
    #[cfg(not(windows))]
    {
        use cap_fs_ext::MetadataExt;
        metadata.nlink() == 1
    }
}

fn populate(
    adapter: &dyn ReadAdapter,
    snapshot: &Snapshot,
    object: &Object,
    root: &source::Root,
    name: &str,
) -> Result<bool, String> {
    let mut reader = adapter.open_object(snapshot, object)?;
    let mut temp = tempfile::NamedTempFile::new_in(root.path()).map_err(|e| e.to_string())?;
    let actual = digest_copy(&mut reader, &mut temp).map_err(|e| e.to_string())?;
    if actual != object.sha256 {
        return Err(format!(
            "original SHA-256 mismatch: expected {}, got {actual}; no copy published",
            object.sha256
        ));
    }
    temp.as_file().sync_all().map_err(|e| e.to_string())?;
    match temp.persist_noclobber(root.path().join(name)) {
        Ok(_) => Ok(false),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
            verify_cache(root, name, &object.sha256)?;
            Ok(true)
        }
        Err(e) => Err(format!("publish verified cache copy: {}", e.error)),
    }
}

fn digest_copy(reader: &mut dyn Read, writer: &mut dyn Write) -> io::Result<String> {
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 16 * 1024];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => return Ok(format!("{:x}", digest.finalize())),
            Ok(n) => {
                digest.update(&buffer[..n]);
                writer.write_all(&buffer[..n])?;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}

pub(super) fn local_path(path: &Path) -> Result<PathBuf, String> {
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(format!("path must not traverse '..': {}", path.display()));
    }
    Ok(path)
}

pub(super) fn prepare_directory(path: &Path, create: bool) -> Result<(), String> {
    let mut current = PathBuf::new();
    for part in path.components() {
        current.push(part);
        if !matches!(part, Component::Normal(_)) {
            continue;
        }
        let metadata = directory_metadata(&current, create)
            .map_err(|e| format!("{}: {e}", current.display()))?;
        if !metadata.is_dir() || is_link(&metadata) {
            return Err(format!(
                "directory must not traverse links: {}",
                current.display()
            ));
        }
    }
    Ok(())
}

fn directory_metadata(path: &Path, create: bool) -> io::Result<fs::Metadata> {
    match fs::symlink_metadata(path) {
        Err(error) if create && error.kind() == io::ErrorKind::NotFound => {
            match fs::create_dir(path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
            fs::symlink_metadata(path)
        }
        observed => observed,
    }
}

fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x0400;
        metadata.file_attributes() & REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.file_type().is_symlink()
}

pub(super) fn overlaps(a: &Path, b: &Path) -> bool {
    under(a, b) || under(b, a)
}

fn under(candidate: &Path, boundary: &Path) -> bool {
    #[cfg(windows)]
    {
        let normalize = |p: &Path| {
            let path = p.to_string_lossy().replace('/', "\\").to_lowercase();
            if let Some(unc) = path.strip_prefix(r"\\?\unc\") {
                PathBuf::from(format!(r"\\{unc}"))
            } else {
                PathBuf::from(path.strip_prefix(r"\\?\").unwrap_or(&path))
            }
        };
        normalize(candidate).starts_with(normalize(boundary))
    }
    #[cfg(not(windows))]
    candidate.starts_with(boundary)
}
