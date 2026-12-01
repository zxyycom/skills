//! A single atomic offer; only an independent fixed-item read confirms publication.
use super::IndexReplacement;
use serde_json::json;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub(in crate::resource_records::eagle) struct Pending {
    // The CLI owns only its random offer and private input directory.
    request: PathBuf,
    _input: tempfile::TempDir,
    pub(in crate::resource_records::eagle) until: Instant,
}

impl Drop for Pending {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.request);
    }
}

pub(super) fn submit(
    mailbox: &Path,
    library_id: &str,
    offer: IndexReplacement<'_>,
    timeout: Duration,
) -> io::Result<Pending> {
    let input = tempfile::Builder::new()
        .prefix("rr-set-")
        .rand_bytes(20)
        .tempdir_in(mailbox)?;
    let request = input.path().with_added_extension("request");
    fs::copy(offer.source, input.path().join("fixed-index.json"))?;
    let header = json!({"library":offer.library, "libraryId":library_id, "itemId":offer.id,
        "prior":offer.prior, "next":offer.next});
    let mut file = tempfile::NamedTempFile::new_in(input.path())?;
    file.write_all(header.to_string().as_bytes())?;
    file.persist_noclobber(&request)?;
    Ok(Pending {
        request,
        _input: input,
        until: Instant::now() + timeout,
    })
}
