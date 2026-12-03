//! A local, bounded mailbox for fixed-index replacement. Official tools still own Eagle reads and imports.

mod card;
mod note;

pub(in crate::resource_records::eagle) use card::{CardIdentity, CardView};
pub(in crate::resource_records::eagle) use note::ObjectNote;

use super::{
    http::{FileReplacement, IndexReplacement, Replacement},
    index::FixedTrial,
    *,
};
const TOKEN_VAR: &str = "EAGLE_REPLACE_TOKEN";
const ADDRESS: std::net::SocketAddr =
    std::net::SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 41597);

pub(super) fn configured_transport(
    library: &Path,
    _library_id: &str,
    item_id: Option<&str>,
    trial: Option<FixedTrial>,
) -> Result<Box<dyn Transport>, String> {
    let token = std::env::var(TOKEN_VAR);
    match (trial, token) {
        (Some(_), Ok(_)) => {
            Err("Eagle replacement service and isolated trial are mutually exclusive".into())
        }
        (Some(trial), Err(std::env::VarError::NotPresent)) => Ok(Box::new(trial)),
        (None, Err(std::env::VarError::NotPresent)) => Ok(Box::new(Loopback)),
        (_, Err(_)) => Err("Eagle replacement token is invalid".into()),
        (None, Ok(token)) => configured_companion(library, item_id, token),
    }
}

fn configured_companion(
    library: &Path,
    item_id: Option<&str>,
    token: String,
) -> Result<Box<dyn Transport>, String> {
    if !valid_token(&token) {
        return Err("Eagle replacement token is invalid".into());
    }
    let id = item_id
        .ok_or("Eagle replacement service requires RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID")?;
    if !cfg!(windows) {
        return Err("Eagle replacement service requires Windows".into());
    }
    windows_local_path(library)?;
    let library = canonical(library, "replacement target library")?;
    windows_local_path(&library)?;
    Ok(Box::new(Companion {
        library,
        item_id: id.into(),
        token,
        address: ADDRESS,
        official: Box::new(Loopback),
    }))
}

fn valid_token(token: &str) -> bool {
    token.len() >= 32
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

// Canonical Windows paths may be verbatim; only local disk paths can be made
// interoperable with Eagle's ordinary drive-letter paths. Reject ADS and devices.
fn windows_local_path(path: &Path) -> Result<String, String> {
    let raw = path.to_str().ok_or("replacement path is not Unicode")?;
    let ordinary = raw.strip_prefix(r"\\?\").unwrap_or(raw);
    let bytes = ordinary.as_bytes();
    if bytes.len() < 3
        || !bytes[0].is_ascii_alphabetic()
        || bytes[1] != b':'
        || bytes[2] != b'\\'
        || ordinary[2..].contains(':')
        || ordinary[2..].contains('/')
        || ordinary.chars().any(|c| c.is_control())
    {
        return Err(
            "replacement path must be an absolute local drive path without alternate streams"
                .into(),
        );
    }
    Ok(ordinary.to_owned())
}

pub(super) struct Companion {
    library: PathBuf,
    item_id: String,
    token: String,
    address: std::net::SocketAddr,
    official: Box<dyn Transport>,
}

#[cfg(test)]
impl Companion {
    pub(super) fn fixture(eagle: &mut Eagle, id: &str, address: std::net::SocketAddr) {
        let official = std::mem::replace(&mut eagle.transport, Box::new(Loopback));
        eagle.transport = Box::new(Self {
            library: eagle.library.clone(),
            item_id: id.into(),
            token: "x".repeat(32),
            address,
            official,
        });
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
        if self.item_id != offer.id || !same_path(&self.library, offer.library) {
            return Replacement::NotInvoked;
        }
        let paths = windows_local_path(offer.source)
            .and_then(|_| canonical(offer.source, "replacement source"))
            .and_then(|source| {
                if within(&source, &self.library) {
                    return Err("replacement source is inside the library".into());
                }
                Ok((
                    windows_local_path(&self.library)?,
                    windows_local_path(&source)?,
                ))
            });
        match paths {
            Ok((library, source)) => super::http::replace_file(FileReplacement {
                address: self.address,
                token: &self.token,
                library: &library,
                id: offer.id,
                source: &source,
                prior: offer.prior,
            }),
            Err(_) => Replacement::NotInvoked,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn token_and_windows_paths_are_strict() {
        assert!(valid_token(&"a".repeat(32)));
        assert!(!valid_token(&"a".repeat(31)));
        assert!(!valid_token(&format!("{}\r", "a".repeat(32))));
        for path in [
            r"\\server\share\a",
            r"\\?\UNC\server\share\a",
            r"\\.\C:\a",
            r"C:\a:stream",
        ] {
            assert!(windows_local_path(Path::new(path)).is_err(), "{path}");
        }
        assert_eq!(
            windows_local_path(Path::new(r"\\?\C:\dir\a")).unwrap(),
            r"C:\dir\a"
        );
    }
}
