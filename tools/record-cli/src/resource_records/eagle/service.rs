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
use wire::{Exchange, Outcome};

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
}

impl Companion {
    fn new(mailbox: PathBuf, library: PathBuf, library_id: &str, item_id: &str) -> Self {
        Self {
            mailbox,
            library,
            library_id: library_id.into(),
            item_id: item_id.into(),
            official: Box::new(Loopback),
        }
    }

    #[cfg(test)]
    pub(super) fn fixture(eagle: &mut Eagle, mailbox: PathBuf, id: &str) {
        let mut companion = Self::new(mailbox, eagle.library.clone(), &eagle.library_id, id);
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
        let result = Exchange::replacement(&offer).send(self)?;
        Ok(match result.outcome {
            Outcome::Refused => {
                eprintln!(
                    "Eagle companion refused before SDK invocation: {}",
                    result.code
                );
                Replacement::NotInvoked
            }
            Outcome::SdkRejected => Replacement::Rejected,
            Outcome::SdkSettled | Outcome::SdkError | Outcome::Ready => Replacement::Unconfirmed,
        })
    }
}

impl Transport for Companion {
    fn sync_card_display(&self, plan: &Value) -> Result<(), String> {
        let mut payload = plan.clone();
        let revision = payload
            .as_object_mut()
            .and_then(|p| p.remove("revision"))
            .ok_or("Eagle INVALID_PLAN: missing current index revision")?;
        let prior = revision
            .as_str()
            .filter(|v| valid_hash(v))
            .ok_or("invalid revision")?;
        let bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        let next = sha(&bytes);
        let result = Exchange::display(prior, &next, &bytes).send(self)?;
        match result.outcome {
            Outcome::SdkSettled => Ok(()),
            Outcome::Refused => Err(format!(
                "Eagle DISPLAY_CONFLICT: service refused: {}",
                result.code
            )),
            _ => {
                Err("Eagle DISPLAY_UNVERIFIED: SDK did not confirm; read back before retry".into())
            }
        }
    }

    fn call(&self, tool: Tool, params: Value) -> Result<Value, String> {
        self.official.call(tool, params)
    }

    fn can_replace_index(&self) -> bool {
        true
    }

    fn probe_index_writer(&self, prior: &str) -> Result<(), String> {
        let result = Exchange::probe(prior)
            .send(self)
            .map_err(|e| format!("Eagle companion unavailable before write: {e}"))?;
        if result.outcome != Outcome::Ready {
            return Err(format!(
                "Eagle companion refused write preflight: {}",
                result.code
            ));
        }
        Ok(())
    }

    fn replace_index(&self, offer: IndexReplacement<'_>) -> Replacement {
        self.replace(offer).unwrap_or_else(|error| {
            eprintln!("Eagle companion replacement unconfirmed: {error}");
            Replacement::Unconfirmed
        })
    }
}

fn local_drive(dir: &Path) -> bool {
    use std::path::{Component, Prefix};
    !cfg!(windows)
        || matches!(dir.components().next(), Some(Component::Prefix(prefix))
        if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}
