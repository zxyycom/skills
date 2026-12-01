use super::{Metadata, Operation, identifier, nonempty, registration_fields, version_reference};

pub(super) fn check(op: &Operation) -> Result<(), String> {
    match op {
        Operation::RegisterAuto {
            request_id,
            metadata,
            source,
            expected_sha256,
            ..
        } => initial(
            source,
            expected_sha256.as_deref(),
            metadata,
            Some(request_id),
        ),
        Operation::Register {
            source,
            expected_sha256,
            metadata,
            ..
        } => initial(source, expected_sha256.as_deref(), metadata, None),
        Operation::Successor {
            request_id,
            successor_of,
            set,
            target_id,
            source,
            expected_sha256,
            replace_member,
            ..
        } => {
            nonempty(request_id, "request_id")?;
            version_reference(successor_of)?;
            if let Some(id) = target_id {
                target(id)?;
            }
            replacement(
                source.as_deref(),
                expected_sha256.as_deref(),
                replace_member.as_deref(),
            )?;
            set.validate()
        }
        _ => unreachable!("only register operations enter registration validation"),
    }
}

fn initial(
    source: &str,
    digest: Option<&str>,
    metadata: &Metadata,
    request_id: Option<&str>,
) -> Result<(), String> {
    if let Some(id) = request_id {
        nonempty(id, "request_id")?;
    }
    registration_fields(source, digest)?;
    if request_id.is_some() && metadata.title.is_none() {
        return Err("title must be nonempty text".into());
    }
    metadata.validate()
}

fn target(id: &str) -> Result<(), String> {
    if id == "auto"
        || (!id.is_empty() && !id.starts_with('0') && id.bytes().all(|b| b.is_ascii_digit()))
    {
        Ok(())
    } else {
        Err("target_id must be auto or a positive canonical decimal string".into())
    }
}

fn replacement(
    source: Option<&str>,
    digest: Option<&str>,
    member: Option<&str>,
) -> Result<(), String> {
    if let Some(source) = source {
        registration_fields(source, digest)?;
        if member.is_some_and(|v| !identifier(v)) {
            return Err("invalid replace_member".into());
        }
    } else if digest.is_some() || member.is_some() {
        return Err("replace_member and expected_sha256 require source".into());
    }
    Ok(())
}
