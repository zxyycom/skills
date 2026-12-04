//! The companion publishes one local snapshot; the client never discovers by network probing.

#[cfg(windows)]
mod windows;

#[cfg(windows)]
use crate::resource_records::eagle::library_binding;
use crate::resource_records::eagle::library_identity;
use serde::Deserialize;
use std::{
    net::{Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
};

pub(super) type SettingsReader = Box<dyn Fn() -> Result<Settings, String>>;

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Settings {
    port: u16,
    // Missing and null are distinct; only an explicit null means stopped.
    #[serde(deserialize_with = "Deserialize::deserialize")]
    session: Option<Session>,
    #[serde(default, deserialize_with = "present_preference")]
    port_preference: Option<PortPreference>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(untagged)]
enum PortPreference {
    Auto(Auto),
    Fixed(u16),
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Auto {
    Auto,
}

fn present_preference<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<PortPreference>, D::Error> {
    PortPreference::deserialize(deserializer).map(Some)
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Session {
    id: String,
    pub(super) token: String,
    pub(super) library_path: PathBuf,
    mode: Mode,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Mode {
    Read,
    ReadWrite,
}

impl Settings {
    #[cfg(any(windows, test))]
    pub(super) fn parse(bytes: &[u8]) -> Result<Self, String> {
        let settings: Self =
            serde_json::from_slice(bytes).map_err(|_| "invalid original service settings")?;
        if settings.port == 0
            || matches!(settings.port_preference, Some(PortPreference::Fixed(0)))
            || settings
                .session
                .as_ref()
                .is_some_and(|session| !session.valid())
        {
            return Err("invalid original service settings".into());
        }
        Ok(settings)
    }

    pub(super) fn bound_session(&self, library: &Path) -> Result<&Session, String> {
        let session = self
            .session
            .as_ref()
            .ok_or("original service is stopped; start it from the Eagle panel")?;
        if library_identity(library)? != library_identity(&session.library_path)? {
            return Err("original service session is bound to a different library".into());
        }
        Ok(session)
    }

    pub(super) fn address(&self) -> SocketAddr {
        SocketAddr::from((Ipv4Addr::LOCALHOST, self.port))
    }

    pub(super) fn verify_unchanged(&self, read: &SettingsReader) -> Result<(), String> {
        let current = read()?;
        if current != *self {
            return Err("original service session changed".into());
        }
        Ok(())
    }
}

#[cfg(any(windows, test))]
impl Session {
    fn valid(&self) -> bool {
        let safe_token_character = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_');
        valid_session_id(&self.id)
            && self.token.len() == 43
            && self.token.bytes().all(safe_token_character)
            // A 32-byte base64url key leaves the final character's low two bits zero.
            && b"AEIMQUYcgkosw048".contains(&self.token.as_bytes()[42])
            && library_identity(&self.library_path).is_ok()
    }
}

impl Session {
    pub(super) fn permits_replace(&self) -> bool {
        self.mode == Mode::ReadWrite
    }
}

#[cfg(any(windows, test))]
fn valid_session_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            14 => b == b'4',
            19 => matches!(b, b'8' | b'9' | b'a' | b'b'),
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        })
}

pub(super) fn local_reader() -> Result<SettingsReader, String> {
    #[cfg(windows)]
    {
        let home =
            std::env::var_os("LOCALAPPDATA").ok_or("original service requires LOCALAPPDATA")?;
        let home = library_binding(Path::new(&home))
            .map_err(|_| "invalid LOCALAPPDATA for original settings")?;
        let directory = home.join("resource-records").join("eagle-replace-http");
        Ok(Box::new(move || windows::read_settings(&directory)))
    }
    #[cfg(not(windows))]
    {
        Err("the Eagle original service settings are supported on Windows".into())
    }
}
