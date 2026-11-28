pub(super) mod confirmation;
mod replay;

use super::registration::Origin;
use super::{Item, ItemStatus, Observation, Report, Request, Target, WriteAdapter};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

const VERSION: u32 = 1;

pub(super) struct Recovery {
    dir: PathBuf,
    prefix: String,
    library: Library,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Library {
    id: String,
    path: PathBuf,
    adapter: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    version: u32,
    library: Library,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recovery_dir: Option<PathBuf>,
    request: Request,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum Event {
    Pending {
        index: usize,
        plan: Value,
        #[serde(skip_serializing_if = "Option::is_none")]
        origin: Option<Origin>,
    },
    Receipt {
        index: usize,
    },
    Verified {
        index: usize,
        observation: Observation,
    },
    Failed {
        index: usize,
        reason: String,
    },
    Stopped {
        index: usize,
        reason: String,
        observation: Observation,
    },
    ConfirmedCurrentState {
        index: usize,
        confirmation: confirmation::ConfirmationRecord,
    },
}

impl Event {
    fn index(&self) -> usize {
        match self {
            Self::Pending { index, .. }
            | Self::Receipt { index }
            | Self::Verified { index, .. }
            | Self::Failed { index, .. }
            | Self::Stopped { index, .. }
            | Self::ConfirmedCurrentState { index, .. } => *index,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Reconciliation {
    journal: PathBuf,
    status: ItemStatus,
    reason: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    operations: Vec<Item>,
    #[serde(skip_serializing_if = "Option::is_none")]
    observed_at_stop: Option<StoppedObservation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    origin: Option<Origin>,
    #[serde(skip)]
    confirmed_replay: bool,
}

#[derive(Clone, Serialize)]
struct StoppedObservation {
    index: usize,
    reason: String,
    observation: Observation,
}

impl Recovery {
    pub(super) fn bind(target: &Target) -> Result<Self, String> {
        let dir = physical_dir(&target.recovery_dir, "recovery directory")?;
        let path = physical_dir(&target.library_path, "library directory")?;
        if dir.starts_with(&path) || path.starts_with(&dir) {
            return Err("recovery directory and library must be disjoint".into());
        }
        if target.adapter.trim().is_empty() {
            return Err("adapter binding must not be empty".into());
        }
        let digest = Sha256::digest(target.library_id.as_bytes());
        Ok(Self {
            dir,
            prefix: format!("resource-batch-{digest:x}-"),
            library: Library {
                id: target.library_id.clone(),
                path,
                adapter: target.adapter.clone(),
            },
        })
    }

    fn lock_path(&self) -> PathBuf {
        self.dir.join(format!("{}lock", self.prefix))
    }

    pub(super) fn directory(&self) -> &Path {
        &self.dir
    }

    pub(super) fn library_path(&self) -> &Path {
        &self.library.path
    }

    pub(super) fn inspect(
        &self,
        request: &Request,
        adapter: &mut dyn WriteAdapter,
        report: &mut Report,
    ) -> Result<bool, String> {
        // An existing lock may be stale. Readback is observational only even
        // when another writer may still be active; it never clears the lock.
        let locked = self.is_locked()?;
        let outstanding = self.inspect_locked(request, adapter, report)?;
        if locked {
            report.reason =
                Some("writer lock exists; verify owner before any manual recovery".into());
        }
        Ok(locked || outstanding)
    }

    fn is_locked(&self) -> Result<bool, String> {
        self.lock_path()
            .symlink_metadata()
            .map(|_| true)
            .or_else(missing_as_false)
            .map_err(|e| e.to_string())
    }

    pub(super) fn inspect_locked(
        &self,
        request: &Request,
        adapter: &mut dyn WriteAdapter,
        report: &mut Report,
    ) -> Result<bool, String> {
        let mut paths = Vec::new();
        for entry in fs::read_dir(&self.dir).map_err(|e| format!("read recovery directory: {e}"))? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(&self.prefix) && name.ends_with(".jsonl"))
            {
                paths.push(entry.path());
            }
        }
        paths.sort();
        report.reconciliation = paths
            .into_iter()
            .filter_map(|path| replay::reconcile(path, self, request, adapter))
            .collect();
        if !report.reconciliation.is_empty() {
            let reason = if report
                .reconciliation
                .iter()
                .any(|entry| entry.confirmed_replay)
            {
                "request contains an operation already resolved in a confirmed journal; submit only unattempted operations"
            } else {
                "unfinished journal; read-only reconciliation performed, no operation replayed"
            };
            report.reason = Some(reason.into());
        }
        Ok(!report.reconciliation.is_empty())
    }

    pub(super) fn lock(&self) -> Result<Option<Lock>, String> {
        let path = self.lock_path();
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => Ok(Some(Lock {
                path,
                file: Some(file),
            })),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(None),
            Err(e) => Err(format!("acquire writer lock: {e}")),
        }
    }

    pub(super) fn start(&self, request: &Request) -> Result<Writer, String> {
        let (file, path) = tempfile::Builder::new()
            .prefix(&self.prefix)
            .suffix(".jsonl")
            .tempfile_in(&self.dir)
            .map_err(|e| format!("create journal: {e}"))?
            .keep()
            .map_err(|e| format!("retain journal: {e}"))?;
        let mut writer = Writer {
            file,
            path,
            poisoned: false,
        };
        writer
            .append(&Header {
                version: VERSION,
                library: self.library.clone(),
                recovery_dir: Some(self.dir.clone()),
                request: request.clone(),
            })
            .map_err(|e| format!("persist journal header: {e}"))?;
        #[cfg(unix)]
        File::open(&self.dir)
            .and_then(|d| d.sync_all())
            .map_err(|e| format!("persist journal directory entry: {e}"))?;
        Ok(writer)
    }
}

fn physical_dir(path: &Path, field: &str) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err(format!("{field} must be explicitly absolute"));
    }
    // Canonicalization normalizes the physical spelling (including case on
    // Windows); inspect every component first to refuse directory aliases.
    for entry in path.ancestors() {
        let meta = entry
            .symlink_metadata()
            .map_err(|e| format!("{field} {}: {e}", entry.display()))?;
        if !meta.is_dir() || is_link(&meta) {
            return Err(format!(
                "{field} is not a physical directory: {}",
                entry.display()
            ));
        }
    }
    path.canonicalize().map_err(|e| format!("{field}: {e}"))
}

fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT also catches directory junctions.
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.file_type().is_symlink()
}

fn missing_as_false(e: io::Error) -> io::Result<bool> {
    if e.kind() == io::ErrorKind::NotFound {
        Ok(false)
    } else {
        Err(e)
    }
}

pub(super) struct Lock {
    path: PathBuf,
    file: Option<File>,
}

impl Lock {
    pub(super) fn release(mut self) -> io::Result<()> {
        self.file.take();
        fs::remove_file(&self.path)
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if self.file.take().is_some() {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(super) struct Writer {
    file: File,
    pub(super) path: PathBuf,
    poisoned: bool,
}

impl Writer {
    pub(super) fn append(&mut self, entry: &impl Serialize) -> io::Result<()> {
        if self.poisoned {
            return Err(io::Error::other(
                "previous journal append could not be rolled back",
            ));
        }
        let mut bytes = serde_json::to_vec(entry)?;
        bytes.push(b'\n');
        let start = self.file.stream_position()?;
        if let Err(error) = self
            .file
            .write_all(&bytes)
            .and_then(|()| self.file.sync_all())
        {
            // A failed receipt append must not strand a torn line in front of
            // the stop evidence. Restore the verified prefix before retrying.
            if let Err(rollback) = self.rewind_to(start) {
                self.poisoned = true;
                return Err(io::Error::other(format!(
                    "{error}; journal prefix restoration failed: {rollback}"
                )));
            }
            return Err(error);
        }
        Ok(())
    }

    fn rewind_to(&mut self, offset: u64) -> io::Result<()> {
        self.file.set_len(offset)?;
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.sync_all()
    }
}
