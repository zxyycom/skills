//! A local, bounded mailbox for fixed-index replacement. Official tools still own Eagle reads and imports.

mod card;
mod note;
mod wire;

pub(in crate::resource_records::eagle) use card::{CardIdentity, CardView};
pub(in crate::resource_records::eagle) use note::ObjectNote;

use super::{
    http::{IndexReplacement, Replacement},
    index::FixedTrial,
    *,
};
pub(super) use wire::Pending;

const MAILBOX_VAR: &str = "RESOURCE_RECORDS_EAGLE_SERVICE_DIR";

pub(super) fn configured_transport(
    library: &Path,
    library_id: &str,
    item_id: Option<&str>,
    trial: Option<FixedTrial>,
) -> Result<Box<dyn Transport>, String> {
    let mailbox = std::env::var_os(MAILBOX_VAR).map(PathBuf::from);
    match (trial, mailbox) {
        (Some(_), Some(_)) => {
            Err("Eagle companion and isolated trial are mutually exclusive".into())
        }
        (Some(trial), None) => Ok(Box::new(trial)),
        (None, None) => Ok(Box::new(Loopback)),
        (None, Some(mailbox)) => {
            let id =
                item_id.ok_or("Eagle companion requires RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID")?;
            if !cfg!(windows) || !mailbox.is_absolute() {
                return Err(
                    "Eagle companion requires an absolute Windows mailbox directory".into(),
                );
            }
            let library = canonical(library, "companion target library")?;
            Ok(Box::new(Companion::new(mailbox, library, library_id, id)))
        }
    }
}

pub(super) struct Companion {
    mailbox: PathBuf,
    library: PathBuf,
    library_id: String,
    item_id: String,
    official: Box<dyn Transport>,
    readback_timeout: Duration,
}

impl Companion {
    fn new(mailbox: PathBuf, library: PathBuf, library_id: &str, item_id: &str) -> Self {
        Self {
            mailbox,
            library,
            library_id: library_id.into(),
            item_id: item_id.into(),
            official: Box::new(Loopback),
            readback_timeout: Duration::from_secs(30),
        }
    }

    #[cfg(test)]
    pub(super) fn fixture(eagle: &mut Eagle, mailbox: PathBuf, id: &str, timeout: Duration) {
        let mut companion = Self::new(mailbox, eagle.library.clone(), &eagle.library_id, id);
        companion.readback_timeout = timeout;
        companion.official = std::mem::replace(&mut eagle.transport, Box::new(Loopback));
        eagle.transport = Box::new(companion);
    }

    fn checked_mailbox(&self) -> Result<PathBuf, String> {
        let dir = canonical(&self.mailbox, "companion mailbox")?;
        let is_library = dir.ancestors().any(|p| {
            p.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("library"))
        });
        if !local_drive(&dir)
            || !dir.is_dir()
            || is_library
            || within(&dir, &self.library)
            || within(&self.library, &dir)
        {
            return Err(
                "Eagle companion mailbox must be a dedicated directory outside any library".into(),
            );
        }
        Ok(dir)
    }

    fn replace(&self, offer: IndexReplacement<'_>) -> Result<Replacement, String> {
        if self.item_id != offer.id || !same_path(&self.library, offer.library) {
            return Err("offered library or fixed item differs from CLI binding".into());
        }
        wire::submit(
            &self.checked_mailbox()?,
            &self.library_id,
            offer,
            self.readback_timeout,
        )
        .map(Replacement::Submitted)
        .map_err(|e| format!("could not submit fixed index: {e}"))
    }
}

impl Transport for Companion {
    fn call(&self, tool: Tool, params: Value) -> Result<Value, super::http::CallError> {
        self.official.call(tool, params)
    }

    fn can_replace_index(&self) -> bool {
        true
    }

    fn replace_index(&self, offer: IndexReplacement<'_>) -> Replacement {
        self.replace(offer).unwrap_or_else(|error| {
            eprintln!("Eagle companion request not submitted: {error}");
            Replacement::NotInvoked
        })
    }
}

fn local_drive(dir: &Path) -> bool {
    use std::path::{Component, Prefix};
    !cfg!(windows)
        || matches!(dir.components().next(), Some(Component::Prefix(prefix))
        if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}
