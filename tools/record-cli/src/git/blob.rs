//! Bind a Git blob payload to its advertised object identity.
use super::{GitError, command};
use sha2::Digest;
use std::path::Path;

pub(super) fn read_blob(root: &Path, oid: &str) -> Result<Vec<u8>, GitError> {
    let bytes = command(root, &["cat-file", "blob", oid], None)?;
    verify_blob(oid, &bytes)?;
    Ok(bytes)
}

/// Verify payloads for both single-object reads and batch frames.
pub(super) fn verify_blob(oid: &str, bytes: &[u8]) -> Result<(), GitError> {
    let prefix = format!("blob {}\0", bytes.len());
    let actual = match oid.len() {
        40 => checked_sha1(prefix.as_bytes(), bytes)?,
        64 => {
            let mut hash = sha2::Sha256::new();
            hash.update(prefix.as_bytes());
            hash.update(bytes);
            format!("{:x}", hash.finalize())
        }
        _ => return Err(GitError::InvalidOutput("invalid oid")),
    };
    if actual != oid {
        return Err(GitError::InvalidOutput("blob identity mismatch"));
    }
    Ok(())
}

/// SHA-1 collision detection covers both Git's object header and its payload.
pub(super) fn checked_sha1(prefix: &[u8], bytes: &[u8]) -> Result<String, GitError> {
    let mut hash = sha1collisiondetection::Sha1CD::configure()
        .detect_collisions(true)
        .build();
    hash.update(prefix);
    hash.update(bytes);
    let digest = hash
        .finalize_cd()
        .map_err(|_| GitError::InvalidOutput("SHA-1 collision detected"))?;
    Ok(format!("{digest:x}"))
}
