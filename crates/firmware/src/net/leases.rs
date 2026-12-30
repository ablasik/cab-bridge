//! Gives addresses to the computer at the cable and to the phone in the network of the desk.

use super::udp_socket;
use core::net::Ipv4Addr;
use edge_dhcp::server::{Lease, Server, ServerOptions};
use edge_dhcp::{Options, Packet};
use heapless::LinearMap;
use smoltcp::iface::{SocketHandle, SocketSet};
use smoltcp::socket::udp::Socket;
use smoltcp::wire::{IpAddress, IpEndpoint};

const SERVER: u16 = 67;
const CLIENT: u16 = 68;
/// The longest DHCP message.
const LONGEST: usize = 576;

/// Which addresses a network gives.
#[derive(Debug, Clone, Copy)]
pub struct Range {
    pub first: u8,
    pub last: u8,
    /// A phone leaves a network without a way out. The computer at the cable must keep its own.
    pub is_router: bool,
}

pub struct Leases {
    socket: SocketHandle,
    own: Ipv4Addr,
    range: Range,
    given: LinearMap<Ipv4Addr, Lease, 8>,
}

impl Leases {
    pub fn new(own: Ipv4Addr, range: Range, sockets: &mut SocketSet<'static>) -> Self {
        Self {
            socket: sockets.add(udp_socket(SERVER, 1, LONGEST)),
            own,
            range,
            given: LinearMap::new(),
        }
    }

    const fn address(&self, last: u8) -> Ipv4Addr {
        let [a, b, c, _] = self.own.octets();
        Ipv4Addr::new(a, b, c, last)
    }

    /// `seconds` since the start.
    pub fn poll(&mut self, sockets: &mut SocketSet<'static>, seconds: u64) {
        let socket = sockets.get_mut::<Socket<'_>>(self.socket);
        let mut question = [0; LONGEST];
        let Ok(length) = socket.recv_slice(&mut question).map(|got| got.0) else {
            return;
        };
        let question = question.get(..length).unwrap_or_default();
        let Ok(question) = Packet::decode(question) else {
            return;
        };
        let mut server = Server {
            now: || seconds,
            range_start: self.address(self.range.first),
            range_end: self.address(self.range.last),
            leases: core::mem::take(&mut self.given),
        };
        let mut options = ServerOptions::new(self.own, None);
        let own = [self.own];
        if self.range.is_router {
            options.gateways = &own;
            options.dns = &own;
        }
        let mut room = Options::buf();
        let mut answer = [0; LONGEST];
        if let Some(reply) = server.handle_request(&mut room, &options, &question)
            && let Ok(answer) = reply.encode(&mut answer)
        {
            // One that asks for more time has its address already.
            let to = if question.ciaddr.is_unspecified() {
                Ipv4Addr::BROADCAST
            } else {
                question.ciaddr
            };
            let to = IpEndpoint::new(IpAddress::Ipv4(to), CLIENT);
            // Without room the client asks again.
            socket.send_slice(answer, to).unwrap_or_default();
        }
        self.given = server.leases;
    }
}
