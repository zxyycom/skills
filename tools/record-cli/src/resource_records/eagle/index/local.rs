//! Bound, reusable local mirrors and private staging outside Eagle.

use super::*;
use std::io::Write;

impl Eagle {
    pub(in crate::resource_records) fn set_index_cache_dir(
        &mut self,
        dir: &Path,
    ) -> Result<(), String> {
        let absolute = std::path::absolute(dir).map_err(|e| format!("Eagle index cache: {e}"))?;
        self.check_local_path(&absolute)?;
        self.index_cache = Some(absolute);
        Ok(())
    }

    pub(super) fn check_local_path(&self, path: &Path) -> Result<(), String> {
        if path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        {
            return Err("Eagle index cache: parent traversal is not allowed".into());
        }
        for entry in path.ancestors() {
            match fs::symlink_metadata(entry) {
                Ok(_) => {
                    let root = canonical(entry, "local directory")?;
                    if within(&root, &self.library) || !root.is_dir() {
                        return Err(
                            "Eagle local directory must be outside the bound library".into()
                        );
                    }
                    return Ok(());
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("Eagle local directory: {e}")),
            }
        }
        Err("Eagle local directory: no accessible ancestor".into())
    }

    pub(in crate::resource_records::eagle) fn stage_dir(
        &self,
    ) -> Result<tempfile::TempDir, String> {
        let dir = std::env::temp_dir();
        self.check_local_path(&dir)?;
        tempfile::Builder::new()
            .prefix("resource-records-eagle-")
            .tempdir_in(dir)
            .map_err(|e| format!("Eagle local stage: {e}"))
    }

    // An OS-held advisory lock: the empty file is not a journal or a stale
    // ownership marker. Exit releases the lock even if the process crashed.
    pub(super) fn hold_fixed_writer(&self) -> Result<(), String> {
        let mut held = self.fixed_writer.borrow_mut();
        if held.is_some() {
            return Ok(());
        }
        let dir = self.prepare_local_dir(&self.default_cache()?)?;
        let library = self.library.to_string_lossy();
        let key = if cfg!(windows) {
            library.to_lowercase()
        } else {
            library.into_owned()
        };
        let path = dir.join(format!("fixed-writer-{}.lock", sha(key.as_bytes())));
        check_mirror_target(&path)?;
        let handle = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|e| format!("Eagle fixed writer lock: {e}"))?;
        handle
            .try_lock()
            .map_err(|e| format!("Eagle fixed writer lock: {e}"))?;
        *held = Some(handle);
        Ok(())
    }

    pub(in crate::resource_records::eagle) fn mirror_index(
        &self,
        loaded: &Loaded,
    ) -> Result<(), String> {
        let default;
        let chosen = if let Some(dir) = &self.index_cache {
            dir
        } else {
            default = self.default_cache()?;
            &default
        };
        let dir = self.prepare_local_dir(chosen)?;
        let target = dir.join(format!("resource-records-eagle-{}.json", self.cache_key()));
        check_mirror_target(&target)?;
        let mut temp =
            tempfile::NamedTempFile::new_in(&dir).map_err(|e| format!("Eagle index cache: {e}"))?;
        temp.write_all(&loaded.bytes)
            .and_then(|()| temp.as_file().sync_all())
            .map_err(|e| format!("Eagle index cache: {e}"))?;
        temp.persist(target)
            .map_err(|e| format!("Eagle index cache publication: {e}"))?;
        Ok(())
    }

    pub(super) fn default_cache(&self) -> Result<PathBuf, String> {
        #[cfg(test)]
        if let Some(dir) = &self.fixture_cache_home {
            return Ok(dir.clone());
        }
        let absolute_var = |name| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        let home = if cfg!(windows) {
            absolute_var("LOCALAPPDATA")
        } else {
            absolute_var("XDG_CACHE_HOME")
                .or_else(|| absolute_var("HOME").map(|home| home.join(".cache")))
        }
        .ok_or(
            "Eagle index cache: no absolute user cache directory found; provide --index-cache-dir",
        )?;
        Ok(home.join("resource-records").join("eagle-index-v1"))
    }

    pub(super) fn prepare_local_dir(&self, dir: &Path) -> Result<PathBuf, String> {
        self.check_local_path(dir)?;
        fs::create_dir_all(dir).map_err(|e| format!("Eagle local directory: {e}"))?;
        let dir = canonical(dir, "local directory")?;
        self.check_local_path(&dir)?;
        Ok(dir)
    }

    fn cache_key(&self) -> String {
        let binding = match &self.fixed_index_id {
            Some(id) => json!([self.library, self.library_id, id]),
            None => json!([self.library, self.library_id]),
        };
        sha(binding.to_string().as_bytes())
    }
}

fn check_mirror_target(target: &Path) -> Result<(), String> {
    match fs::symlink_metadata(target) {
        Ok(meta) if meta.is_file() && !meta.file_type().is_symlink() => Ok(()),
        Ok(_) => Err("Eagle index cache: destination is not a regular file".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Eagle index cache: {e}")),
    }
}
