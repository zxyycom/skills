//! Verify the listener on the same TCP connection before sending credentials or paths.

use super::{DeadlineStream, TIMEOUT, framing};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write as _,
    io::{self, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    time::Instant,
};

pub(super) fn connect(address: SocketAddr, token: &str) -> Result<DeadlineStream, String> {
    let deadline = Instant::now() + TIMEOUT;
    let mut random = [0; 32];
    getrandom::fill(&mut random).map_err(|e| format!("generate companion nonce: {e}"))?;
    let mut nonce = String::with_capacity(64);
    for byte in random {
        let _ = write!(nonce, "{byte:02x}");
    }
    let stream = TcpStream::connect_timeout(&address, TIMEOUT)
        .map_err(|e| format!("connect to Eagle companion: {e}"))?;
    verify(DeadlineStream { stream, deadline }, address, token, &nonce)
        .map_err(|detail| format!("verify Eagle companion session: {detail}; check the paired plugin and start a fresh session"))
}

fn verify(
    mut stream: DeadlineStream,
    address: SocketAddr,
    token: &str,
    nonce: &str,
) -> Result<DeadlineStream, String> {
    write!(stream, "GET /v1/session-proof HTTP/1.1\r\nHost: {address}\r\nConnection: keep-alive\r\nX-Resource-Records-Nonce: {nonce}\r\n\r\n")
        .map_err(|e| format!("send challenge: {e}"))?;
    let mut reader = BufReader::new(stream);
    let proof = read_proof(&mut reader)?;
    let expected = session_proof(token, address.port(), nonce);
    let mismatch = expected
        .bytes()
        .zip(proof)
        .fold(0, |bits, (a, b)| bits | (a ^ b));
    if mismatch != 0 || !reader.buffer().is_empty() {
        return Err("invalid session proof".into());
    }
    Ok(reader.into_inner())
}

fn read_proof(reader: &mut BufReader<DeadlineStream>) -> Result<[u8; 64], String> {
    let header = framing::read_header(reader)?;
    let head = framing::companion_head(&header, "connection")?;
    if head.status != 200
        || head.length != 64
        || !head.kind.eq_ignore_ascii_case("text/plain")
        || !head
            .extra
            .is_some_and(|v| v.eq_ignore_ascii_case("keep-alive"))
    {
        return Err(format!("invalid proof response (HTTP {})", head.status));
    }
    let mut proof = [0; 64];
    reader
        .read_exact(&mut proof)
        .map_err(|e| format!("read proof: {e}"))?;
    Ok(proof)
}

pub(in crate::resource_records::eagle) fn session_proof(
    token: &str,
    port: u16,
    nonce: &str,
) -> String {
    // RFC 2104 HMAC-SHA-256 with the snapshot's validated 43-byte ASCII key.
    let mut inner_pad = [0x36; 64];
    let mut outer_pad = [0x5c; 64];
    for (index, byte) in token.bytes().enumerate() {
        inner_pad[index] ^= byte;
        outer_pad[index] ^= byte;
    }
    let inner = Sha256::new()
        .chain_update(inner_pad)
        .chain_update(format!("resource-records-companion/v1:{port}:{nonce}"))
        .finalize();
    format!(
        "{:x}",
        Sha256::new()
            .chain_update(outer_pad)
            .chain_update(inner)
            .finalize()
    )
}

pub(super) fn send_control(
    stream: &mut DeadlineStream,
    address: SocketAddr,
    route: &str,
    token: &str,
    body: &str,
) -> io::Result<()> {
    write!(
        stream,
        "POST {route} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n",
        body.len(),
    )?;
    stream.write_all(body.as_bytes())
}
