use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};

pub(super) fn digest_copy(reader: &mut dyn Read, writer: &mut dyn Write) -> io::Result<String> {
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 16 * 1024];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => return Ok(format!("{:x}", digest.finalize())),
            Ok(n) => {
                digest.update(&buffer[..n]);
                writer.write_all(&buffer[..n])?;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}
