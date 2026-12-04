//! Bounded HTTP/1 request read from a listener owned by this test only.
use std::{
    io::{BufRead, BufReader, Read},
    net::{TcpListener, TcpStream},
    time::{Duration, Instant},
};

pub(in crate::resource_records::eagle) fn accept(listener: &TcpListener) -> TcpStream {
    listener.set_nonblocking(true).unwrap();
    let timeout = Duration::from_secs(4);
    let deadline = Instant::now() + timeout;
    loop {
        match listener.accept() {
            Ok((socket, _)) => {
                socket.set_nonblocking(false).unwrap();
                socket.set_read_timeout(Some(timeout)).unwrap();
                socket.set_write_timeout(Some(timeout)).unwrap();
                return socket;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5))
            }
            Err(e) => panic!("expected a connection to the synthetic listener: {e}"),
        }
    }
}

pub(in crate::resource_records::eagle) fn post(
    socket: &mut TcpStream,
    path: &str,
) -> Option<(Vec<String>, serde_json::Value)> {
    let mut reader = BufReader::new(socket);
    let (line, headers) = request_head(&mut reader)?;
    let mut request = line.split(' ');
    assert_eq!(request.next(), Some("POST"));
    assert_eq!(request.next(), Some(path));
    assert!(matches!(request.next(), Some("HTTP/1.0" | "HTTP/1.1")));
    assert_eq!(request.next(), None);
    let size = header(&headers, "Content-Length").unwrap().parse().unwrap();
    let mut bytes = vec![0; size];
    reader.read_exact(&mut bytes).unwrap();
    Some((headers, serde_json::from_slice(&bytes).unwrap()))
}

pub(in crate::resource_records::eagle) fn proof_challenge(socket: &mut TcpStream) -> String {
    let host = socket.local_addr().unwrap().to_string();
    let mut reader = BufReader::new(socket);
    let (line, headers) = request_head(&mut reader).expect("session proof challenge");
    assert_eq!(line, "GET /v1/session-proof HTTP/1.1");
    assert_eq!(header(&headers, "Host"), Some(host.as_str()));
    assert_eq!(header(&headers, "Connection"), Some("keep-alive"));
    assert_eq!(header(&headers, "Authorization"), None);
    assert_eq!(header(&headers, "Origin"), None);
    assert_eq!(header(&headers, "Content-Length"), None);
    assert_eq!(header(&headers, "Transfer-Encoding"), None);
    assert!(reader.buffer().is_empty(), "unexpected bytes before proof");
    let nonce = header(&headers, "X-Resource-Records-Nonce").unwrap();
    assert_eq!(nonce.len(), 64);
    assert!(
        nonce
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    nonce.to_owned()
}

fn request_head(reader: &mut impl BufRead) -> Option<(String, Vec<String>)> {
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap() == 0 {
        return None;
    }
    let start = line.trim_end_matches("\r\n").to_owned();
    let mut headers = Vec::new();
    loop {
        line.clear();
        assert_ne!(reader.read_line(&mut line).unwrap(), 0);
        if line == "\r\n" {
            break;
        }
        headers.push(line.trim_end().to_owned());
    }
    Some((start, headers))
}

pub(in crate::resource_records::eagle) fn header<'a>(
    headers: &'a [String],
    name: &str,
) -> Option<&'a str> {
    let mut matches = headers.iter().filter_map(|line| {
        let (key, value) = line.split_once(':').expect("valid header field");
        key.eq_ignore_ascii_case(name).then_some(value.trim())
    });
    let value = matches.next();
    assert!(matches.next().is_none(), "duplicate {name} header");
    value
}
