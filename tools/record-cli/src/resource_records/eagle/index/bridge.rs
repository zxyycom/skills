//! Explicit one-shot handoff to the Eagle window plugin, never an HTTP write tool.

use super::{
    super::http::{IndexReplacement, Replacement},
    *,
};

const PROTOCOL: &str = "resource-records-eagle-trial-v2";
const TRIAL_LIBRARY_ID: &str = "fixed-index-trial";
const TRIAL_VARIABLE: &str = "RESOURCE_RECORDS_EAGLE_TRIAL_LIBRARY";
const MISSING_SOURCE_VARIABLE: &str = "RESOURCE_RECORDS_EAGLE_TRIAL_MISSING_SOURCE";
const HANDOFF_TIMEOUT: Duration = Duration::from_secs(120);

pub(in crate::resource_records::eagle) struct FixedTrial {
    missing_source: bool,
}

impl FixedTrial {
    pub(in crate::resource_records::eagle) fn from_environment(
        library: &Path,
        library_id: &str,
    ) -> Result<Option<Self>, String> {
        let approved = std::env::var_os(TRIAL_VARIABLE).map(PathBuf::from);
        Self::from_approval(library, library_id, approved.as_deref())
    }

    fn from_approval(
        library: &Path,
        library_id: &str,
        approved: Option<&Path>,
    ) -> Result<Option<Self>, String> {
        let Some(approved) = approved else {
            return Ok(None);
        };
        if !cfg!(feature = "eagle-maintenance-trial") {
            return Err("Eagle UNSUPPORTED: isolated trial requires the non-production eagle-maintenance-trial feature".into());
        }
        let target = canonical(library, "trial target")?;
        if !cfg!(windows)
            || library_id != TRIAL_LIBRARY_ID
            || !approved.is_absolute()
            || !same_path(&canonical(approved, "trial authorization")?, &target)
            || !target
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("test.library"))
        {
            return Err("Eagle WRONG_LIBRARY: fixed trial requires explicitly pinned test.library and --library-id fixed-index-trial".into());
        }
        Ok(Some(Self {
            missing_source: std::env::var(MISSING_SOURCE_VARIABLE).as_deref() == Ok("1"),
        }))
    }

    fn handoff(&self, offer: IndexReplacement<'_>) -> Result<Replacement, String> {
        let seed = offer.seed.ok_or("no independent seed binding")?;
        let dir = offer
            .source
            .parent()
            .ok_or("fixed trial source has no parent")?;
        let request = dir.join("replace-request.json");
        let body = json!({
            "format":PROTOCOL, "library":offer.library, "itemId":offer.id, "seedTag":seed,
            "prior":offer.prior, "next":offer.next, "missingSource":self.missing_source
        });
        fs::write(&request, body.to_string()).map_err(|e| e.to_string())?;
        eprintln!(
            "Eagle fixed trial: paste this request path into the trial window within 120 seconds: {}",
            request.display()
        );
        let receipt = wait_receipt(&dir.join("replace-receipt.json"))?;
        verify_receipt(&receipt, &offer, seed)
    }
}

impl Transport for FixedTrial {
    fn call(&self, tool: Tool, params: Value) -> Result<Value, super::super::http::CallError> {
        Loopback.call(tool, params)
    }

    fn can_replace_index(&self) -> bool {
        true
    }

    fn replace_index(&self, offer: IndexReplacement<'_>) -> Replacement {
        self.handoff(offer).unwrap_or_else(|error| {
            eprintln!("Eagle fixed trial: {error}");
            Replacement::Unconfirmed
        })
    }
}

fn wait_receipt(path: &Path) -> Result<Value, String> {
    let until = Instant::now() + HANDOFF_TIMEOUT;
    loop {
        match fs::read(path) {
            Ok(bytes) => return serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.to_string()),
            Err(_) if Instant::now() >= until => return Err("trial receipt timed out".into()),
            Err(_) => thread::sleep(Duration::from_millis(200)),
        }
    }
}

fn verify_receipt(
    body: &Value,
    offer: &IndexReplacement<'_>,
    seed: &str,
) -> Result<Replacement, String> {
    if body["itemId"] != offer.id
        || body["next"] != offer.next
        || body["seedTag"] != seed
        || body["format"] != PROTOCOL
    {
        return Err("trial receipt identity mismatch".into());
    }
    eprintln!("Eagle fixed trial SDK outcome: {}", body["outcome"]);
    Ok(if body["outcome"] == "rejected" {
        Replacement::Rejected
    } else {
        Replacement::Unconfirmed
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trial_requires_explicit_approval() {
        assert!(
            FixedTrial::from_approval(Path::new("unused"), "unused", None)
                .unwrap()
                .is_none()
        );
    }

    #[cfg(not(feature = "eagle-maintenance-trial"))]
    #[test]
    fn production_rejects_trial_before_touching_the_library() {
        let result = FixedTrial::from_approval(
            Path::new("nonexistent-library"),
            "fixed-index-trial",
            Some(Path::new("nonexistent-library")),
        );
        assert!(
            matches!(result, Err(error) if error.contains("requires the non-production eagle-maintenance-trial feature"))
        );
    }
}
