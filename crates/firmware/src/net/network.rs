//! One network with everything the desk offers in it.

use super::frames::Frames;
use super::leases::{Leases, Range};
use super::names::{GROUP, Names};
use super::visitor::{Question, Visitor};
use super::{DOOR, tcp_socket};
use crate::http::Response;
use crate::time::Instant;
use alloc::boxed::Box;
use core::net::Ipv4Addr;
use smoltcp::iface::{Config, Interface, SocketHandle, SocketSet};
use smoltcp::socket::{dhcpv4, tcp};
use smoltcp::wire::{DhcpOption, EthernetAddress, IpCidr, Ipv4Cidr};

/// A browser needs three at once: the page, its styles and its script. More of them wait.
const VISITORS: usize = 4;

/// So that the router shows a name.
static OPTIONS: [DhcpOption<'static>; 1] = [DhcpOption {
    kind: 12,
    data: crate::network::HOST.as_bytes(),
}];

#[derive(Debug, Clone, Copy)]
pub enum Address {
    /// It belongs to the desk, which gives the others theirs.
    Own(Ipv4Addr, Range),
    /// From the router.
    Asked,
}

enum Addresses {
    Given(Box<Leases>),
    Asked(SocketHandle),
}

pub struct Network {
    frames: Frames,
    interface: Interface,
    sockets: SocketSet<'static>,
    addresses: Addresses,
    names: Names,
    visitors: [Visitor; VISITORS],
    /// One for the app inside and one for whoever knocks meanwhile.
    doors: [SocketHandle; 2],
}

fn time(now: Instant) -> smoltcp::time::Instant {
    smoltcp::time::Instant::from_micros(now.as_ticks().cast_signed())
}

fn set_address(interface: &mut Interface, address: Option<Ipv4Cidr>) {
    interface.update_ip_addrs(|all| {
        all.clear();
        // There is room for one.
        all.extend(address.map(IpCidr::Ipv4));
    });
}

impl Network {
    pub fn new(card: EthernetAddress, seed: u64, address: Address, now: Instant) -> Self {
        let mut frames = Frames::default();
        let mut config = Config::new(card.into());
        config.random_seed = seed;
        let mut interface = Interface::new(config, &mut frames, time(now));
        let mut sockets = SocketSet::new(alloc::vec![]);
        let addresses = match address {
            Address::Own(own, range) => {
                set_address(&mut interface, Some(Ipv4Cidr::new(own, 24)));
                Addresses::Given(Box::new(Leases::new(own, range, &mut sockets)))
            }
            Address::Asked => {
                let mut client = dhcpv4::Socket::new();
                client.set_outgoing_options(&OPTIONS);
                Addresses::Asked(sockets.add(client))
            }
        };
        // The table of groups is empty.
        interface.join_multicast_group(GROUP).unwrap_or_default();
        Self {
            names: Names::new(&mut sockets),
            visitors: core::array::from_fn(|_| Visitor::new(&mut sockets, now)),
            doors: core::array::from_fn(|_| sockets.add(tcp_socket(256, 1536))),
            frames,
            interface,
            sockets,
            addresses,
        }
    }

    pub const fn frames(&mut self) -> &mut Frames {
        &mut self.frames
    }

    pub fn address(&self) -> Option<Ipv4Addr> {
        self.interface.ipv4_addr()
    }

    pub fn announce(&mut self, name: &str) {
        self.names.announce(name);
    }

    pub fn poll(&mut self, now: Instant) {
        let sockets = &self.sockets;
        let free = self.visitors.iter().any(|visitor| visitor.is_free(sockets));
        self.frames.keep_waiting(!free);
        self.interface
            .poll(time(now), &mut self.frames, &mut self.sockets);
        match &mut self.addresses {
            Addresses::Given(leases) => {
                leases.poll(&mut self.sockets, now.as_ticks() / 1_000_000);
            }
            Addresses::Asked(client) => {
                let client = self.sockets.get_mut::<dhcpv4::Socket<'_>>(*client);
                match client.poll() {
                    Some(dhcpv4::Event::Configured(given)) => {
                        set_address(&mut self.interface, Some(given.address));
                        let routes = self.interface.routes_mut();
                        routes.remove_default_ipv4_route();
                        if let Some(router) = given.router {
                            // There is room for one way out.
                            let added = routes.add_default_ipv4_route(router);
                            debug_assert!(added.is_ok());
                        }
                    }
                    Some(dhcpv4::Event::Deconfigured) => set_address(&mut self.interface, None),
                    None => {}
                }
            }
        }
        if let Some(own) = self.address() {
            self.names.poll(&mut self.sockets, own, now);
        }
        for visitor in &mut self.visitors {
            visitor.poll(&mut self.sockets, now);
        }
        for door in self.doors {
            let socket = self.sockets.get_mut::<tcp::Socket<'_>>(door);
            if !socket.is_open() {
                // Only a port of 0 is refused.
                socket.listen(DOOR).unwrap_or_default();
            }
        }
    }

    pub fn question(&mut self) -> Option<Question> {
        let sockets = &self.sockets;
        let mut visitors = self.visitors.iter_mut();
        visitors.find_map(|visitor| visitor.question(sockets))
    }

    pub fn serves(&self) -> bool {
        self.visitors.iter().any(Visitor::is_served)
    }

    pub fn answer(&mut self, answer: &Response) {
        for visitor in &mut self.visitors {
            if visitor.waits_for_answer() {
                visitor.answer(answer);
            }
        }
    }

    /// Somebody at the door who is not `inside`.
    pub fn knocks(&self, inside: Option<SocketHandle>) -> Option<SocketHandle> {
        self.doors.into_iter().find(|door| {
            let socket = self.sockets.get::<tcp::Socket<'_>>(*door);
            Some(*door) != inside && socket.state() == tcp::State::Established
        })
    }

    pub fn stream(&mut self, door: SocketHandle) -> &mut tcp::Socket<'static> {
        self.sockets.get_mut(door)
    }

    pub fn is_open(&self, door: SocketHandle) -> bool {
        let socket = self.sockets.get::<tcp::Socket<'_>>(door);
        socket.may_recv() || socket.can_recv()
    }

    pub fn unanswered(&self, door: SocketHandle) -> usize {
        self.sockets.get::<tcp::Socket<'_>>(door).send_queue()
    }
}
