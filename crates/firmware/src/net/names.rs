//! Answers to `dragonbridge.local`, so that nobody has to type an address.

use super::udp_socket;
use crate::time::{Instant, seconds, since};
use alloc::string::String;
use core::net::{Ipv4Addr, Ipv6Addr};
use edge_mdns::domain::base::Ttl;
use edge_mdns::host::{Host, Service, ServiceAnswers};
use edge_mdns::{HostAnswersMdnsHandler, MdnsHandler as _, MdnsRequest, MdnsResponse};
use smoltcp::iface::{SocketHandle, SocketSet};
use smoltcp::socket::udp::Socket;
use smoltcp::wire::{IpAddress, IpEndpoint};

/// Where everybody asks, RFC 6762.
pub const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const PORT: u16 = 5353;
const LONGEST: usize = 768;

pub struct Names {
    socket: SocketHandle,
    /// Without one it stays silent.
    name: Option<String>,
    /// How often it still tells its name by itself, and when it last did.
    left: u8,
    told: Option<Instant>,
}

impl Names {
    pub fn new(sockets: &mut SocketSet<'static>) -> Self {
        let mut socket = udp_socket(PORT, 2, LONGEST);
        // RFC 6762, section 11.
        socket.set_hop_limit(Some(255));
        Self {
            socket: sockets.add(socket),
            name: None,
            left: 0,
            told: None,
        }
    }

    /// Twice, RFC 6762, section 8.3.
    pub fn announce(&mut self, name: &str) {
        self.name = Some(name.into());
        self.left = 2;
        self.told = None;
    }

    pub fn poll(&mut self, sockets: &mut SocketSet<'static>, own: Ipv4Addr, now: Instant) {
        let Some(name) = &self.name else {
            return;
        };
        let everybody = IpEndpoint::new(IpAddress::Ipv4(GROUP), PORT);
        let socket = sockets.get_mut::<Socket<'_>>(self.socket);
        let mut question = [0; LONGEST];
        if let Ok((length, from)) = socket.recv_slice(&mut question) {
            // One that asks from another port does not listen to the group.
            let legacy = from.endpoint.port != PORT;
            let request = MdnsRequest::Request {
                legacy,
                multicast: from.local_address == Some(everybody.addr),
                data: question.get(..length).unwrap_or_default(),
            };
            let to = if legacy { from.endpoint } else { everybody };
            answer(socket, name, own, request, to);
        }
        let due = self.told.is_none_or(|told| since(now, told) >= seconds(1));
        if self.left > 0 && due {
            self.left -= 1;
            self.told = Some(now);
            answer(socket, name, own, MdnsRequest::None, everybody);
        }
    }
}

fn answer(
    socket: &mut Socket<'_>,
    name: &str,
    own: Ipv4Addr,
    request: MdnsRequest<'_>,
    to: IpEndpoint,
) {
    let host = Host {
        hostname: name,
        ipv4: own,
        ipv6: Ipv6Addr::UNSPECIFIED,
        ttl: Ttl::from_secs(120),
    };
    let page = Service {
        name,
        priority: 0,
        weight: 0,
        service: "_http",
        protocol: "_tcp",
        port: super::WEB_PORT,
        service_subtypes: &[],
        txt_kvs: &[],
    };
    let mut handler = HostAnswersMdnsHandler::new(ServiceAnswers::new(&host, &page));
    let mut room = [0; LONGEST];
    // Everything fits into one message. Who sent nonsense gets no answer.
    if let Ok(MdnsResponse::Reply { data, .. } | MdnsResponse::Partial { data, .. }) =
        handler.handle(request, &mut room)
    {
        // Who hears nothing asks again.
        socket.send_slice(data, to).unwrap_or_default();
    }
}
