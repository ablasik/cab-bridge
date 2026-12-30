//! The settings kept in the controller, over its web server (crates/firmware/src/network.rs). It is on
//! the USB network of the controller, or on Wi-Fi.
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

use super::wifi;
use crate::commands::serial::virtual_desk;
use crate::error::{BridgeError, Refusal, Result};

const USB_ADDRESS: &str = "192.168.7.1";
const TIMEOUT: Duration = Duration::from_secs(2);
const MAX_ANSWER: u64 = 64 * 1024;

/// The page of the virtual desk of the window, one port above its line.
pub fn virtual_page(port: &str) -> Option<SocketAddr> {
    let line = virtual_desk(port)?;
    Some(SocketAddr::new(line.ip(), line.port().checked_add(1)?))
}

/// Ask the controller connected on `port`. A form makes it a POST. `key` is the password of the desk, for Wi-Fi only.
///
/// # Errors
///
/// Fails when the desk is not reachable or refuses the request.
pub fn request(port: &str, path: &str, form: Option<&str>, key: Option<&str>) -> Result<String> {
    if let Some(page) = virtual_page(port) {
        return exchange(page, USB_ADDRESS, path, form, None).map_err(BridgeError::Unreachable)?;
    }
    let key = key.filter(|_| port == wifi::HOST);
    let host = if port == wifi::HOST {
        wifi::HOST
    } else {
        USB_ADDRESS
    };
    exchange((host, 80), host, path, form, key).map_err(BridgeError::Unreachable)?
}

/// The outer error is the connection, the inner one is what the controller refused.
fn exchange(
    address: impl ToSocketAddrs,
    host: &str,
    path: &str,
    form: Option<&str>,
    key: Option<&str>,
) -> std::io::Result<Result<String>> {
    let address = address.to_socket_addrs()?.next();
    let address = address.ok_or_else(|| std::io::Error::from(ErrorKind::NotFound))?;
    let mut socket = TcpStream::connect_timeout(&address, TIMEOUT)?;
    socket.set_read_timeout(Some(TIMEOUT))?;
    socket.set_write_timeout(Some(TIMEOUT))?;

    let method = if form.is_some() { "POST" } else { "GET" };
    let body = form.unwrap_or_default();
    let key = key.map_or(String::new(), |k| format!("X-CabBridge-Key: {k}\r\n"));
    write!(
        socket,
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nX-CabBridge: 1\r\n{key}\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )?;

    let mut answer = Vec::new();
    let mut buf = [0u8; 2048];
    let mut socket = socket.take(MAX_ANSWER);
    loop {
        if let Some(done) = parse(&answer) {
            return Ok(done);
        }
        match socket.read(&mut buf)? {
            0 => return Err(ErrorKind::UnexpectedEof.into()),
            n => answer.extend_from_slice(buf.get(..n).ok_or(ErrorKind::InvalidData)?),
        }
    }
}

/// The body once it is complete, as an error for any status but 200.
fn parse(answer: &[u8]) -> Option<Result<String>> {
    let end = answer.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(answer.get(..end)?).to_ascii_lowercase();
    let mut lines = head.lines();
    let status = lines.next()?.split(' ').nth(1)?.to_owned();
    if status == "401" {
        return Some(Err(BridgeError::NeedsCable));
    }
    let ok = status == "200";
    let length: usize = lines
        .filter_map(|l| l.strip_prefix("content-length:"))
        .find_map(|v| v.trim().parse().ok())?;
    let body = answer.get(end + 4..end + 4 + length)?;
    let body = String::from_utf8_lossy(body).into_owned();
    Some(if ok {
        Ok(body)
    } else {
        Err(BridgeError::Refused(Refusal::of(body)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talks_to_the_controller() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let controller = std::thread::spawn(move || {
            let answers = ["HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\n{\"a", "\""];
            let refusal = ["HTTP/1.1 400 Bad Request\r\ncontent-length: 2\r\n\r\nno"];
            let mut requests = Vec::new();
            for parts in [&answers[..], &refusal[..]] {
                let (mut socket, _) = listener.accept().unwrap();
                let mut buf = [0u8; 1024];
                let mut request = String::new();
                while !request.ends_with("\r\n\r\n") && !request.ends_with("lever=1") {
                    let n = socket.read(&mut buf).unwrap();
                    request.push_str(&String::from_utf8_lossy(&buf[..n]));
                }
                requests.push(request);
                for part in parts {
                    socket.write_all(part.as_bytes()).unwrap();
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
            requests
        });
        let get = exchange(address, "x", "/api/config", None, None).unwrap();
        assert_eq!(get.unwrap(), "{\"a\"");
        let post = exchange(address, "x", "/api/lever", Some("lever=1"), Some("abc")).unwrap();
        assert!(matches!(post, Err(BridgeError::Refused(Refusal::Other(why))) if why == "no"));

        let requests = controller.join().unwrap();
        assert!(requests[0].starts_with("GET /api/config HTTP/1.1\r\n"));
        assert!(
            requests[1].starts_with("POST /api/lever") && requests[1].ends_with("\r\n\r\nlever=1")
        );
        assert!(requests[1].contains("X-CabBridge: 1\r\nX-CabBridge-Key: abc\r\n"));
        assert!(!requests[0].contains("Key"));
        let refused = parse(b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: x\r\n\r\n");
        assert!(matches!(refused, Some(Err(BridgeError::NeedsCable))));
    }
}
