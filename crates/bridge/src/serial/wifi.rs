//! The protocol stream of a W board (crates/firmware/src/network.rs), read like a serial port.
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use crate::error::{BridgeError, Result};

use super::protocol::{parse_key, with_checksum};

/// Name the controller announces over mDNS. The UI passes it in place of a serial port.
pub const HOST: &str = "dragonbridge.local";
const PORT: u16 = 7070;
/// The controller sends 125 frames a second, so silence means the link is gone.
const SILENCE: Duration = Duration::from_secs(3);

pub struct WifiStream {
    socket: TcpStream,
    last_data: Instant,
}

/// `key` is the password that the desk told over the cable.
///
/// # Errors
///
/// Fails without a password, when the desk is not found or does not answer, and when it refuses the password.
pub fn connect(key: Option<&str>) -> Result<WifiStream> {
    let key = key.ok_or(BridgeError::NeedsCable)?;
    let addresses = (HOST, PORT)
        .to_socket_addrs()
        .map_err(BridgeError::NotOnWifi)?;
    let mut failed = BridgeError::NotOnWifi(ErrorKind::NotFound.into());
    for address in addresses {
        match TcpStream::connect_timeout(&address, SILENCE) {
            Ok(socket) => {
                let mut stream = WifiStream::new(socket).map_err(BridgeError::WifiSilent)?;
                stream.log_in(key)?;
                return Ok(stream);
            }
            Err(e) => failed = BridgeError::WifiSilent(e),
        }
    }
    Err(failed)
}

impl WifiStream {
    /// # Errors
    ///
    /// Fails when the socket does not take its settings.
    pub fn new(socket: TcpStream) -> std::io::Result<Self> {
        socket.set_read_timeout(Some(Duration::from_millis(100)))?;
        socket.set_write_timeout(Some(Duration::from_millis(100)))?;
        socket.set_nodelay(true)?;
        Ok(Self {
            socket,
            last_data: Instant::now(),
        })
    }

    /// The desk sends nothing before the right password.
    ///
    /// # Errors
    ///
    /// Fails when the desk does not answer, or refuses because of the password, another computer or old firmware.
    pub fn log_in(&mut self, key: &str) -> Result {
        self.write_all(with_checksum(&format!("$W,{key}")).as_bytes())
            .map_err(BridgeError::WifiSilent)?;
        // Byte by byte: what follows the answer belongs to the reader.
        let (mut line, mut byte) = (Vec::new(), [0u8]);
        while byte[0] != b'\n' && line.len() < 64 {
            match self.read(&mut byte) {
                Ok(_) => line.push(byte[0]),
                Err(e) if e.kind() == ErrorKind::TimedOut => {}
                Err(e) => return Err(BridgeError::WifiSilent(e)),
            }
        }
        match parse_key(String::from_utf8_lossy(&line).trim()) {
            Some("ok") => Ok(()),
            Some("no") => Err(BridgeError::NeedsCable),
            Some("busy") => Err(BridgeError::Busy),
            _ => Err(BridgeError::OldFirmware),
        }
    }
}

impl Read for WifiStream {
    /// Same contract as a serial port: `TimedOut` means no data yet, other errors end the link.
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.socket.read(buf) {
            Ok(0) => Err(ErrorKind::ConnectionAborted.into()),
            Ok(n) => {
                self.last_data = Instant::now();
                Ok(n)
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                if self.last_data.elapsed() > SILENCE {
                    Err(std::io::Error::new(ErrorKind::ConnectionAborted, "no data"))
                } else {
                    Err(ErrorKind::TimedOut.into())
                }
            }
            Err(e) => Err(e),
        }
    }
}

impl Write for WifiStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.socket.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.socket.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desk_asks_for_its_password() {
        let ask = |answer: &'static [u8]| {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (mut desk, _) = listener.accept().unwrap();
            desk.write_all(answer).unwrap();
            let mut stream = WifiStream::new(socket).unwrap();
            let result = stream.log_in("abcdefghjkmn");
            let mut heard = [0u8; 64];
            let n = desk.read(&mut heard).unwrap();
            let line = String::from_utf8_lossy(&heard[..n]).into_owned();
            assert_eq!(parse_key(line.trim()), Some("abcdefghjkmn"));
            let mut rest = [0u8; 64];
            let n = stream.read(&mut rest).unwrap_or(0);
            (result, rest[..n].to_vec())
        };
        let line = |text: &str| -> &'static [u8] {
            Box::leak(with_checksum(text).into_boxed_str()).as_bytes()
        };
        let ok = [line("$W,ok"), b"$A,1"].concat().leak();
        let (taken, rest) = ask(ok);
        assert!(taken.is_ok() && rest == b"$A,1");
        assert!(matches!(ask(line("$W,no")).0, Err(BridgeError::NeedsCable)));
        assert!(matches!(ask(line("$W,busy")).0, Err(BridgeError::Busy)));
        let old = ask(b"$A,8192,4096,0|B,0000000000000000|C,0000\n").0;
        assert!(matches!(old, Err(BridgeError::OldFirmware)));
        assert!(matches!(connect(None), Err(BridgeError::NeedsCable)));
    }

    #[test]
    fn reads_like_a_serial_port() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let mut stream = WifiStream::new(socket).unwrap();
        let (mut controller, _) = listener.accept().unwrap();
        let mut buf = [0u8; 64];

        assert_eq!(
            stream.read(&mut buf).unwrap_err().kind(),
            ErrorKind::TimedOut
        );
        controller.write_all(b"$A,1").unwrap();
        assert_eq!(stream.read(&mut buf).unwrap(), 4);

        stream.last_data -= SILENCE * 2;
        assert_eq!(
            stream.read(&mut buf).unwrap_err().kind(),
            ErrorKind::ConnectionAborted
        );
        drop(controller);
        assert_eq!(
            stream.read(&mut buf).unwrap_err().kind(),
            ErrorKind::ConnectionAborted
        );
    }
}
