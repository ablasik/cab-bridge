//! The protocol stream of a W board (src-firmware/firmware/net.cpp), read like a serial port.
use std::io::{Error, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// Name the controller announces over mDNS. The UI passes it in place of a serial port.
pub const HOST: &str = "dragonbridge.local";
const PORT: u16 = 7070;
/// The controller sends 125 frames a second, so silence means the link is gone.
const SILENCE: Duration = Duration::from_secs(3);

pub struct WifiStream {
    socket: TcpStream,
    last_data: Instant,
}

pub fn connect() -> Result<WifiStream, String> {
    let addresses = (HOST, PORT)
        .to_socket_addrs()
        .map_err(|e| format!("Controller not found on Wi-Fi: {e}"))?;
    let mut error = "Controller not found on Wi-Fi".to_string();
    for address in addresses {
        match TcpStream::connect_timeout(&address, SILENCE) {
            Ok(socket) => return WifiStream::new(socket).map_err(|e| e.to_string()),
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
