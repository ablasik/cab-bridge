//! The cable as a socket: Windows has no serial port without a driver. Its buffers are as small as those of a terminal.

use crate::say;
use socket2::{Domain, Socket, Type};
use std::io::{ErrorKind, Read as _, Result, Write as _};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};

pub struct Port {
    listener: TcpListener,
    stream: Option<TcpStream>,
}

impl Port {
    pub fn plug_in() -> Result<Self> {
        let listener = Socket::new(Domain::IPV4, Type::STREAM, None)?;
        // A connection takes them over.
        listener.set_send_buffer_size(1024)?;
        listener.set_recv_buffer_size(4096)?;
        listener.bind(&SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0).into())?;
        listener.listen(1)?;
        listener.set_nonblocking(true)?;
        let listener = TcpListener::from(listener);
        say(&format!("usb {}", listener.local_addr()?));
        Ok(Self {
            listener,
            stream: None,
        })
    }

    /// Whether somebody has the port open.
    pub fn is_open(&mut self) -> bool {
        if let Some(stream) = &self.stream {
            let gone = match stream.peek(&mut [0]) {
                Ok(waiting) => waiting == 0,
                Err(e) => e.kind() != ErrorKind::WouldBlock,
            };
            if gone {
                self.stream = None;
            }
        }
        if self.stream.is_none()
            && let Ok((stream, _)) = self.listener.accept()
            && stream.set_nonblocking(true).is_ok()
            && stream.set_nodelay(true).is_ok()
        {
            self.stream = Some(stream);
        }
        self.stream.is_some()
    }

    fn stream(&mut self) -> Result<&mut TcpStream> {
        Ok(self.stream.as_mut().ok_or(ErrorKind::NotConnected)?)
    }

    pub fn read(&mut self, bytes: &mut [u8]) -> Result<usize> {
        self.stream()?.read(bytes)
    }

    pub fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        self.stream()?.write(bytes)
    }
}
