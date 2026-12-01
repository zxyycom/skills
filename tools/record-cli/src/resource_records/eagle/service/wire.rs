//! A single atomic offer; only an independent fixed-item read confirms publication.
use super::*;
use std::io::Write;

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
) -> Result<Pending, String> {
    let prepare = || -> io::Result<Pending> {
        let input = tempfile::Builder::new()
            .prefix("rr-set-")
            .rand_bytes(20)
            .tempdir_in(mailbox)?;
        let name = input.path().file_name().unwrap().to_string_lossy();
        let request = mailbox.join(format!("{name}.request"));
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
    };
    prepare().map_err(|e| format!("could not submit fixed index: {e}"))
}
