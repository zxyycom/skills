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
    let mut request = line.trim_end_matches("\r\n").split(' ');
    assert_eq!(request.next(), Some("POST"));
    assert_eq!(request.next(), Some(path));
    assert!(matches!(request.next(), Some("HTTP/1.0" | "HTTP/1.1")));
    assert_eq!(request.next(), None);
    let mut headers = Vec::new();
    loop {
        line.clear();
        assert_ne!(reader.read_line(&mut line).unwrap(), 0);
        if line == "\r\n" {
            break;
        }
        headers.push(line.trim_end().to_owned());
    }
    let size = header(&headers, "Content-Length").unwrap().parse().unwrap();
    let mut bytes = vec![0; size];
    reader.read_exact(&mut bytes).unwrap();
    Some((headers, serde_json::from_slice(&bytes).unwrap()))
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
