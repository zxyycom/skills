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
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap() == 0 {
        return None;
    }
    assert_eq!(line, format!("POST {path} HTTP/1.0\r\n"));
    let mut headers = Vec::new();
    loop {
        line.clear();
        assert_ne!(reader.read_line(&mut line).unwrap(), 0);
        if line == "\r\n" {
            break;
        }
        headers.push(line.trim_end().to_owned());
    }
    let size = headers
        .iter()
        .find_map(|h| h.strip_prefix("Content-Length: "))
        .unwrap()
        .parse()
        .unwrap();
    let mut bytes = vec![0; size];
    reader.read_exact(&mut bytes).unwrap();
    Some((headers, serde_json::from_slice(&bytes).unwrap()))
}
