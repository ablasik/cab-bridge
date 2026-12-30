//! The cable and the network of the desk: a serial port and a socket of this computer.

use crate::cable::Port;
use crate::say;
use cab_bridge_simulator::bench::{Bench, StreamOrder, World};
use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Moves the bytes until the Pico starts again.
pub fn carry(bench: &Bench, ended: &AtomicBool) {
    let mut port = None;
    let mut network = Network::open().expect("a socket");
    while !ended.load(Ordering::SeqCst) {
        {
            let mut world = bench.world();
            if world.unplugged {
                port = None;
                world.cable.open = false;
                world.cable.incoming.clear();
                world.cable.outgoing.clear();
            } else {
                let port = port.get_or_insert_with(|| Port::plug_in().expect("a serial port"));
                carry_cable(port, &mut world);
            }
            network.carry(&mut world);
        }
        std::thread::sleep(Duration::from_micros(300));
    }
}

fn carry_cable(port: &mut Port, world: &mut World) {
    let cable = &mut world.cable;
    cable.open = port.is_open();
    if cable.incoming.is_empty() {
        let mut bytes = [0; 256];
        if let Ok(got) = port.read(&mut bytes) {
            cable.incoming.extend(bytes.iter().take(got));
        }
    }
    // What the PC takes is removed from the 256-byte buffer of the USB library.
    let waiting = cable.outgoing.make_contiguous();
    if !waiting.is_empty()
        && let Ok(gone) = port.write(waiting)
    {
        cable.outgoing.drain(..gone);
    }
}

struct Network {
    listener: TcpListener,
    /// Knocks, and nobody has let it in yet.
    visitor: Option<TcpStream>,
    stream: Option<TcpStream>,
}

/// What the socket takes now. Without a word about the rest: the visitor may be gone.
fn send(stream: &mut TcpStream, waiting: &mut VecDeque<u8>) -> std::io::Result<()> {
    if waiting.is_empty() {
        return Ok(());
    }
    match stream.write(waiting.make_contiguous()) {
        Ok(gone) => {
            waiting.drain(..gone);
            Ok(())
        }
        Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(()),
        Err(e) => Err(e),
    }
}

/// The last words of the desk. Without radio they get lost.
fn end(stream: Option<TcpStream>, words: Vec<u8>, radio: bool) {
    if let Some(mut stream) = stream
        && radio
    {
        // The visitor may be gone already.
        drop(send(&mut stream, &mut words.into()));
        drop(stream.shutdown(Shutdown::Both));
    }
}

impl Network {
    fn open() -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        say(&format!("stream {}", listener.local_addr()?.port()));
        Ok(Self {
            listener,
            visitor: None,
            stream: None,
        })
    }

    fn carry(&mut self, world: &mut World) {
        let radio = world.radio.on;
        for order in std::mem::take(&mut world.stream_orders) {
            match order {
                StreamOrder::Accept => self.stream = self.visitor.take(),
                StreamOrder::Refuse(line) => end(self.visitor.take(), line, radio),
                StreamOrder::Close(rest) => end(self.stream.take(), rest, radio),
            }
        }
        // Without radio nothing leaves and nothing is confirmed, but nobody closes the connection either.
        if !radio {
            return;
        }
        if let Some(stream) = &mut self.stream {
            let pipe = &mut world.stream;
            let mut open = send(stream, &mut pipe.outgoing).is_ok();
            if pipe.incoming.is_empty() {
                let mut bytes = [0; 1460];
                match stream.read(&mut bytes) {
                    Ok(0) => open = false,
                    Ok(got) => pipe.incoming.extend(bytes.iter().take(got)),
                    Err(e) => open &= e.kind() == ErrorKind::WouldBlock,
                }
            }
            if !open {
                pipe.open = false;
                self.stream = None;
            }
        }
        if self.visitor.is_none()
            && world.radio.joined
            && let Ok((stream, _)) = self.listener.accept()
            && stream.set_nonblocking(true).is_ok()
        {
            self.visitor = Some(stream);
            world.visitor = true;
        }
    }
}
