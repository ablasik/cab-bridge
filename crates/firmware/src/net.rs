//! The networks of the desk: the one inside the USB cable, the home network, and the one it opens itself to be set up. The
//! board only carries their frames.

mod frames;
mod leases;
mod names;
mod network;
#[cfg(test)]
mod tests;
mod visitor;

pub use frames::{FRAME, Frames};
pub use names::GROUP;
pub use visitor::Question;

use crate::http::Response;
use crate::network::{CABLE_ADDRESS, HOST, SETUP_ADDRESS, STREAM_PORT};
use crate::time::Instant;
use alloc::boxed::Box;
use alloc::vec;
use core::net::Ipv4Addr;
use leases::Range;
use network::{Address, Network};
use smoltcp::iface::SocketHandle;
use smoltcp::socket::{tcp, udp};
use smoltcp::wire::EthernetAddress;

pub const WEB_PORT: u16 = 80;

/// A bound socket for some messages of this length.
fn udp_socket(port: u16, messages: usize, length: usize) -> udp::Socket<'static> {
    let room = || {
        let marks = vec![udp::PacketMetadata::EMPTY; messages];
        udp::PacketBuffer::new(marks, vec![0; messages * length])
    };
    let mut socket = udp::Socket::new(room(), room());
    // Only a port of 0 is refused.
    socket.bind(port).unwrap_or_default();
    socket
}

fn tcp_socket(receive: usize, send: usize) -> tcp::Socket<'static> {
    let room = |size: usize| tcp::SocketBuffer::new(vec![0; size]);
    let mut socket = tcp::Socket::new(room(receive), room(send));
    // A visitor that is gone makes room for the next one.
    socket.set_timeout(Some(smoltcp::time::Duration::from_secs(8)));
    // Late is worse than small.
    socket.set_nagle_enabled(false);
    socket.set_ack_delay(None);
    socket
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    Cable,
    Home,
    Setup,
}

/// Where the stream of `DragonBridge` comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Door {
    link: Link,
    socket: SocketHandle,
}

/// The hardware addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cards {
    pub cable: [u8; 6],
    pub home: [u8; 6],
    pub setup: [u8; 6],
}

pub struct Net {
    cards: Cards,
    seed: u64,
    cable: Network,
    home: Option<Box<Network>>,
    setup: Option<Box<Network>>,
    stream: Option<Door>,
}

const CABLE: Address = Address::Own(
    CABLE_ADDRESS,
    Range {
        first: 2,
        last: 3,
        is_router: false,
    },
);
const SETUP: Address = Address::Own(
    SETUP_ADDRESS,
    Range {
        first: 16,
        last: 23,
        is_router: true,
    },
);

impl Net {
    /// `seed` is a random number: nobody may guess where a connection starts.
    pub fn new(cards: Cards, seed: u64, now: Instant) -> Self {
        let mut cable = Network::new(EthernetAddress(cards.cable), seed, CABLE, now);
        cable.announce(HOST);
        Self {
            cards,
            seed,
            cable,
            home: None,
            setup: None,
            stream: None,
        }
    }

    fn network(&self, link: Link) -> Option<&Network> {
        match link {
            Link::Cable => Some(&self.cable),
            Link::Home => self.home.as_deref(),
            Link::Setup => self.setup.as_deref(),
        }
    }

    fn network_mut(&mut self, link: Link) -> Option<&mut Network> {
        match link {
            Link::Cable => Some(&mut self.cable),
            Link::Home => self.home.as_deref_mut(),
            Link::Setup => self.setup.as_deref_mut(),
        }
    }

    fn all(&mut self) -> impl Iterator<Item = &mut Network> {
        let radio = [&mut self.home, &mut self.setup].into_iter().flatten();
        core::iter::once(&mut self.cable).chain(radio.map(|network| &mut **network))
    }

    /// Nothing for a network that is not there.
    pub fn frames(&mut self, link: Link) -> Option<&mut Frames> {
        self.network_mut(link).map(Network::frames)
    }

    /// The desk has joined the home network, or lost it.
    pub fn join_home(&mut self, joined: bool, now: Instant) {
        if joined == self.home.is_some() {
            return;
        }
        self.leave(Link::Home);
        self.home = joined.then(|| {
            let card = EthernetAddress(self.cards.home);
            Box::new(Network::new(card, self.seed, Address::Asked, now))
        });
    }

    pub fn open_setup(&mut self, open: bool, now: Instant) {
        if open == self.setup.is_some() {
            return;
        }
        self.leave(Link::Setup);
        self.setup = open.then(|| {
            let card = EthernetAddress(self.cards.setup);
            Box::new(Network::new(card, self.seed, SETUP, now))
        });
    }

    fn leave(&mut self, link: Link) {
        if self.stream.is_some_and(|door| door.link == link) {
            self.stream = None;
        }
    }

    pub fn home_address(&self) -> Option<Ipv4Addr> {
        self.home.as_ref()?.address()
    }

    /// Answers to `name.local` in the home network.
    pub fn announce(&mut self, name: &str) {
        if let Some(home) = &mut self.home {
            home.announce(name);
        }
    }

    /// As often as possible.
    pub fn poll(&mut self, now: Instant) {
        for network in self.all() {
            network.poll(now);
        }
    }

    /// The next question of a browser or the app. `answer` has to come before the next one. A page takes a lot of memory
    /// until it is sent: without enough of it (`roomy`) one waits for the other.
    pub fn question(&mut self, roomy: bool) -> Option<Question> {
        if !roomy && self.all().any(|network| network.serves()) {
            return None;
        }
        self.all().find_map(Network::question)
    }

    pub fn answer(&mut self, answer: &Response) {
        for network in self.all() {
            network.answer(answer);
        }
    }

    // ---- The stream of DragonBridge

    fn knocks(&self) -> Option<Door> {
        let links = [Link::Cable, Link::Home, Link::Setup];
        let inside = |link| self.stream.filter(|door| door.link == link);
        links.into_iter().find_map(|link| {
            let inside = inside(link).map(|door| door.socket);
            let socket = self.network(link)?.knocks(inside)?;
            Some(Door { link, socket })
        })
    }

    fn socket(&mut self, door: Door) -> Option<&mut tcp::Socket<'static>> {
        let network = self.network_mut(door.link)?;
        Some(network.stream(door.socket))
    }

    fn inside(&mut self) -> Option<&mut tcp::Socket<'static>> {
        self.socket(self.stream?)
    }

    pub fn stream_waits(&self) -> bool {
        self.knocks().is_some()
    }

    pub fn stream_refuse(&mut self, line: &[u8]) {
        if let Some(door) = self.knocks()
            && let Some(socket) = self.socket(door)
        {
            // Its room is empty.
            socket.send_slice(line).unwrap_or_default();
            socket.close();
        }
    }

    pub fn stream_accept(&mut self) {
        let door = self.knocks();
        if let Some(old) = self.inside() {
            old.abort();
        }
        self.stream = door;
    }

    pub fn stream_open(&self) -> bool {
        self.stream.is_some_and(|door| {
            let network = self.network(door.link);
            network.is_some_and(|network| network.is_open(door.socket))
        })
    }

    pub fn stream_read(&mut self) -> Option<u8> {
        let mut byte = [0];
        let got = self.inside()?.recv_slice(&mut byte);
        let [byte] = byte;
        (got == Ok(1)).then_some(byte)
    }

    /// Bytes that were sent and not confirmed yet.
    pub fn stream_unanswered(&self) -> usize {
        self.stream.map_or(0, |door| {
            let network = self.network(door.link);
            network.map_or(0, |network| network.unanswered(door.socket))
        })
    }

    pub fn stream_write(&mut self, data: &[u8]) {
        if let Some(socket) = self.inside() {
            // A visitor that is gone gets nothing, and the desk keeps the rest below the room.
            socket.send_slice(data).unwrap_or_default();
        }
    }

    pub fn stream_close(&mut self) {
        if let Some(socket) = self.inside() {
            socket.close();
        }
        self.stream = None;
    }
}

/// Of the stream.
const DOOR: u16 = STREAM_PORT;
