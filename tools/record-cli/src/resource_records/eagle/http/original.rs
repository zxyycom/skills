//! A bounded control exchange followed by a length- and session-checked byte stream.

mod headers;

#[cfg(test)]
mod tests;

use super::{
    DeadlineStream, MAX_CONTROL, TIMEOUT, companion,
    feedback::{self, Diagnostic, Stage},
    framing::{self, CompanionHead},
    settings, valid_item_id,
};
use serde::Deserialize;
use serde_json::json;
use settings::{Settings, SettingsReader};
use std::{
    io::{self, BufReader, Read},
    path::Path,
    time::Instant,
};

pub(in crate::resource_records::eagle) struct Original {
    pub(in crate::resource_records::eagle) length: u64,
    pub(in crate::resource_records::eagle) basename: String,
    // The production reader withholds EOF (and the last chunk) until the response is verified.
    reader: Box<dyn Read>,
}

impl std::fmt::Debug for Original {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Original")
            .field("length", &self.length)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
impl Original {
    pub(in crate::resource_records::eagle) fn fixture(
        basename: String,
        length: u64,
        reader: impl Read + 'static,
    ) -> Self {
        Self {
            basename,
            length,
            reader: Box::new(reader),
        }
    }

    // SDK substitute for historical adapter tests. Production has no path input.
    pub(in crate::resource_records::eagle) fn fixture_item(
        library: &Path,
        item: &serde_json::Value,
    ) -> Result<Self, String> {
        use crate::resource_records::eagle::{canonical, same_path, within};
        if item["isDeleted"] == true {
            return Err("Eagle ITEM_NOT_FOUND: deleted object".into());
        }
        let path = item["filePath"]
            .as_str()
            .ok_or("fixture original missing")?;
        let path = canonical(Path::new(path), "fixture original")?;
        if !within(&path, library) {
            return Err("Eagle ORIGINAL_UNVERIFIED: original outside bound library".into());
        }
        if item["noThumbnail"] != true
            && item["thumbnailPath"]
                .as_str()
                .is_some_and(|p| same_path(Path::new(p), &path))
        {
            return Err("Eagle ORIGINAL_UNVERIFIED: original aliases thumbnail".into());
        }
        let basename = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("missing fixture basename")?
            .to_owned();
        let file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
        let length = file.metadata().map_err(|e| e.to_string())?.len();
        Ok(Self::fixture(basename, length, file))
    }
}

impl Read for Original {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        self.reader.read(output)
    }
}

pub(super) fn open(library: &Path, id: &str) -> Result<Original, String> {
    let read = settings::local_reader().map_err(unavailable)?;
    open_with(library, id, read).map_err(unavailable)
}

fn unavailable(detail: String) -> String {
    format!("Eagle ORIGINAL_UNAVAILABLE: {detail}")
}

fn open_with(library: &Path, id: &str, read: SettingsReader) -> Result<Original, String> {
    if !valid_item_id(id) {
        return Err("invalid original item ID".into());
    }
    let settings = read()?;
    let session = settings.bound_session(library)?;
    // The exact configured target was matched above; send the plugin's spelling
    // so equivalent drive/slash syntax does not change the session's binding.
    let body = json!({"libraryPath": session.library_path, "itemId": id}).to_string();
    if body.len() > MAX_CONTROL {
        return Err("original request exceeds 64 KiB".into());
    }
    let mut stream = companion::connect(settings.address(), &session.token)?;
    require_unchanged(&read, &settings).map_err(|e| e.to_string())?;
    companion::send_control(
        &mut stream,
        settings.address(),
        "/v1/original",
        &session.token,
        &body,
    )
    .map_err(|e| format!("send original request: {e}"))?;
    let mut socket = BufReader::new(stream);
    let (length, basename) = read_original_header(&mut socket, &read, &settings, &session.token)?;
    let reader = VerifiedStream {
        socket,
        remaining: length,
        state: StreamState::Reading,
        read,
        settings,
    };
    Ok(Original {
        length,
        basename,
        reader: Box::new(reader),
    })
}

fn read_original_header(
    socket: &mut BufReader<DeadlineStream>,
    read: &SettingsReader,
    settings: &Settings,
    token: &str,
) -> Result<(u64, String), String> {
    let header = framing::read_header(socket)?;
    let head = framing::companion_head(&header, "content-disposition")?;
    if head.status == 200 {
        return headers::original_headers(head);
    }
    let error = read_rejection(socket, &head, token);
    require_unchanged(read, settings).map_err(|e| e.to_string())?;
    Err(error)
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
enum ReadFailure {
    Rejected { diagnostic: Option<Diagnostic> },
}

fn read_rejection(reader: impl Read, head: &CompanionHead<'_>, token: &str) -> String {
    let summary = format!("original service returned HTTP {}", head.status);
    if !(400..=599).contains(&head.status) {
        return summary;
    }
    match feedback::read_json_body(reader, head) {
        Ok(ReadFailure::Rejected { diagnostic: None }) => summary,
        Ok(ReadFailure::Rejected {
            diagnostic: Some(detail),
        }) if matches!(
            detail.stage,
            Stage::Request | Stage::Session | Stage::Lookup | Stage::OriginalOpen
        ) =>
        {
            format!("{summary}; {}", detail.detail(token))
        }
        Ok(_) => format!("{summary}; invalid original service diagnostic stage"),
        Err(error) => format!("{summary}; {error}"),
    }
}

fn require_unchanged(read: &SettingsReader, settings: &Settings) -> io::Result<()> {
    if !settings.unchanged(read) {
        return Err(io::Error::other(
            "Eagle original session changed or is unavailable",
        ));
    }
    Ok(())
}

enum StreamState {
    Reading,
    Complete,
    Failed,
}

struct VerifiedStream {
    socket: BufReader<DeadlineStream>,
    remaining: u64,
    state: StreamState,
    read: SettingsReader,
    settings: Settings,
}

impl VerifiedStream {
    fn receive(&mut self, output: &mut [u8]) -> io::Result<usize> {
        let limit = self.remaining.min(output.len() as u64) as usize;
        let count = if limit != 0 {
            // Bound a stalled read, not the total duration of valid media streaming.
            self.socket.get_mut().deadline = Instant::now() + TIMEOUT;
            let count = self.socket.read(&mut output[..limit])?;
            if count == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "truncated Eagle original stream",
                ));
            }
            self.remaining -= count as u64;
            count
        } else {
            0
        };
        if self.remaining == 0 {
            self.socket.get_mut().deadline = Instant::now() + TIMEOUT;
            let extra = loop {
                match self.socket.read(&mut [0]) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    result => break result?,
                }
            };
            if extra != 0 {
                return Err(io::Error::other("Eagle original exceeds Content-Length"));
            }
            require_unchanged(&self.read, &self.settings)?;
            self.state = StreamState::Complete;
        }
        Ok(count)
    }
}

impl Read for VerifiedStream {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        match self.state {
            StreamState::Complete => return Ok(0),
            StreamState::Failed => {
                return Err(io::Error::other("Eagle original stream already failed"));
            }
            StreamState::Reading if output.is_empty() => return Ok(0),
            StreamState::Reading => {}
        }
        let result = self.receive(output);
        if result
            .as_ref()
            .is_err_and(|e| e.kind() != io::ErrorKind::Interrupted)
        {
            self.state = StreamState::Failed;
        }
        result
    }
}
