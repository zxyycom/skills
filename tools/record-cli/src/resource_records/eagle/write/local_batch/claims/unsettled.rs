//! Detect import work that a local index restore must not bypass.
use super::{ImportState, Receipt, read_receipt};
use crate::resource_records::eagle::{
    projection::{array, files},
    write::local_index::{LocalIndex, LocalSnapshot, lock_handle},
};
use serde_json::Value;
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs::{self, TryLockError},
    path::Path,
};

pub(in crate::resource_records::eagle::write) fn has_unsettled_imports(
    index: &LocalIndex,
    current: Option<&LocalSnapshot>,
) -> Result<bool, String> {
    if current.is_some_and(|snapshot| {
        snapshot.manifest["pendingImports"]
            .as_object()
            .is_some_and(|m| !m.is_empty())
    }) {
        return Ok(true);
    }
    let committed = current
        .into_iter()
        .flat_map(|snapshot| array(&snapshot.manifest, "resources"))
        .flat_map(files)
        .filter_map(ImportIdentity::from_file)
        .collect();
    let prefix = index.sidecar("import-");
    let prefix = prefix
        .file_name()
        .expect("sidecar has filename")
        .to_string_lossy();
    for entry in fs::read_dir(index.stage_root()).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if is_receipt_name(&entry.file_name(), &prefix)
            && entry_unsettled(index, &committed, &entry.path())?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

#[derive(PartialEq, Eq, Hash)]
struct ImportIdentity<'a> {
    key: &'a str,
    item_id: &'a str,
    sha256: &'a str,
    filename: &'a str,
}

impl<'a> ImportIdentity<'a> {
    fn from_file(file: &'a Value) -> Option<Self> {
        Some(Self {
            key: file["registrationKey"].as_str()?,
            item_id: file["objectId"].as_str()?,
            sha256: file["sha256"].as_str()?,
            filename: file["filename"].as_str()?,
        })
    }
}

fn is_receipt_name(name: &OsStr, prefix: &str) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    #[cfg(windows)]
    let (name, prefix) = (name.to_lowercase(), prefix.to_lowercase());
    name.strip_prefix(&*prefix)
        .and_then(|suffix| suffix.strip_suffix(".json"))
        .is_some_and(crate::resource_records::byte_copy::valid_sha256)
}

fn entry_unsettled(
    index: &LocalIndex,
    committed: &HashSet<ImportIdentity<'_>>,
    path: &Path,
) -> Result<bool, String> {
    let held = lock_handle(&path.with_extension("lock"))?;
    match held.try_lock() {
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(e)) => Err(format!("Eagle import key lock: {e}")),
        Ok(()) => {
            Ok(read_receipt(path, index)?.is_some_and(|row| receipt_unsettled(&row, committed)))
        }
    }
}

fn receipt_unsettled(receipt: &Receipt, committed: &HashSet<ImportIdentity<'_>>) -> bool {
    match &receipt.state {
        ImportState::Prepared => false,
        ImportState::Unknown => true,
        ImportState::Confirmed { item_id } => !committed.contains(&ImportIdentity {
            key: &receipt.registration_key,
            item_id,
            sha256: &receipt.sha256,
            filename: &receipt.filename,
        }),
    }
}
