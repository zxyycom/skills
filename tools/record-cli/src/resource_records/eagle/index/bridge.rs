//! Refuse the removed prototype mailbox; never silently change its target or protocol.

pub(in crate::resource_records::eagle) fn reject_trial_mailbox() -> Result<(), String> {
    reject_trial(std::env::var_os("RESOURCE_RECORDS_EAGLE_TRIAL_LIBRARY").is_some())
}

fn reject_trial(configured: bool) -> Result<(), String> {
    if configured {
        return Err("Eagle UNSUPPORTED: the old fixed-index trial mailbox is no longer a transport; use the same-version historical tooling if required".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
