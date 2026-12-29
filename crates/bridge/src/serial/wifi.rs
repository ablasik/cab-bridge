//! The protocol stream of a W board (src-firmware/firmware/net.cpp), read like a serial port.
use std::io::{Error, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use super::protocol::{parse_key, with_checksum};

/// Name the controller announces over mDNS. The UI passes it in place of a serial port.
pub const HOST: &str = "dragonbridge.local";
const PORT: u16 = 7070;
/// The controller sends 125 frames a second, so silence means the link is gone.
const SILENCE: Duration = Duration::from_secs(3);
pub const NEEDS_CABLE: &str =
    "Connect the desk to this computer with the DATA cable once. After that Wi-Fi works.";

const TOO_OLD: &str = "The desk has an older firmware than this DragonBridge. Connect it with the DATA cable and update it.";

/// Whether the desk refused the connection until something is done with the cable: trying again does not help.
pub fn needs_cable(error: &str) -> bool {
    [NEEDS_CABLE, TOO_OLD].contains(&error)
}

pub struct WifiStream {
    socket: TcpStream,
    last_data: Instant,
}

/// `key` is the password that the desk told over the cable.
pub fn connect(key: Option<&str>) -> Result<WifiStream, String> {
    let key = key.ok_or(NEEDS_CABLE)?;
    let addresses = (HOST, PORT)
        .to_socket_addrs()
        .map_err(|e| format!("Controller not found on Wi-Fi: {e}"))?;
    let mut error = "Controller not found on Wi-Fi".to_string();
    for address in addresses {
        match TcpStream::connect_timeout(&address, SILENCE) {
            Ok(socket) => {
                let mut stream = WifiStream::new(socket).map_err(|e| e.to_string())?;
                stream.log_in(key)?;
                return Ok(stream);
            }
            Err(e) => error = format!("Controller does not answer on Wi-Fi: {e}"),
        }
    }
    Err(error)
}

impl WifiStream {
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
    pub fn log_in(&mut self, key: &str) -> Result<(), String> {
        let silent = |e: Error| format!("Controller does not answer on Wi-Fi: {e}");
        self.write_all(with_checksum(&format!("$W,{key}")).as_bytes())
            .map_err(silent)?;
        // Byte by byte: what follows the answer belongs to the reader.
        let (mut line, mut byte) = (Vec::new(), [0u8]);
        while byte[0] != b'\n' && line.len() < 64 {
            match self.read(&mut byte) {
                Ok(_) => line.push(byte[0]),
                Err(e) if e.kind() == ErrorKind::TimedOut => {}
                Err(e) => return Err(silent(e)),
            }
        }
        match parse_key(String::from_utf8_lossy(&line).trim()) {
            Some("ok") => Ok(()),
            Some("no") => Err(NEEDS_CABLE.into()),
            Some("busy") => Err("Another computer is connected to the desk.".into()),
            _ => Err(TOO_OLD.into()),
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
                    Err(Error::new(ErrorKind::ConnectionAborted, "no data"))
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
        assert_eq!(ask(ok), (Ok(()), b"$A,1".to_vec()));
        assert_eq!(ask(line("$W,no")).0, Err(NEEDS_CABLE.to_string()));
        assert!(ask(line("$W,busy")).0.is_err());
        assert!(
            ask(b"$A,8192,4096,0|B,0000000000000000|C,0000\n")
                .0
                .is_err()
        );
        assert_eq!(connect(None).err(), Some(NEEDS_CABLE.to_string()));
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
