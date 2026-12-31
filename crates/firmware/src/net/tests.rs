//! A computer or a phone at the other end, with the same network code.

use super::*;
use crate::http::{Response, Status};
use crate::time::millis;
use alloc::borrow::Cow;
use alloc::string::{String, ToString as _};
use alloc::vec::Vec;
use smoltcp::iface::{Config, Interface, SocketSet};
use smoltcp::socket::dhcpv4;
use smoltcp::wire::{IpAddress, IpCidr, IpEndpoint, Ipv4Cidr};

const CARDS: Cards = Cards {
    cable: [2, 0, 0, 0, 0, 1],
    home: [2, 0, 0, 0, 0, 2],
    setup: [2, 0, 0, 0, 0, 3],
};

struct Guest {
    frames: Frames,
    interface: Interface,
    sockets: SocketSet<'static>,
    client: SocketHandle,
}

struct Rig {
    net: Net,
    link: Link,
    guest: Guest,
    now: Instant,
}

fn time(now: Instant) -> smoltcp::time::Instant {
    smoltcp::time::Instant::from_micros(i64::try_from(now.as_ticks()).unwrap())
}

impl Guest {
    fn new() -> Self {
        let mut frames = Frames::default();
        let card = EthernetAddress([2, 0, 0, 0, 0, 9]);
        let interface = Interface::new(Config::new(card.into()), &mut frames, time(START));
        let mut sockets = SocketSet::new(vec![]);
        let client = sockets.add(dhcpv4::Socket::new());
        Self {
            frames,
            interface,
            sockets,
            client,
        }
    }

    fn use_address(&mut self, address: Ipv4Cidr) {
        self.interface.update_ip_addrs(|all| {
            all.clear();
            all.push(IpCidr::Ipv4(address)).unwrap();
        });
    }

    fn poll(&mut self, now: Instant) {
        self.interface
            .poll(time(now), &mut self.frames, &mut self.sockets);
        let client = self.sockets.get_mut::<dhcpv4::Socket<'_>>(self.client);
        let given = match client.poll() {
            Some(dhcpv4::Event::Configured(given)) => Some(given.address),
            Some(dhcpv4::Event::Deconfigured) | None => None,
        };
        if let Some(given) = given {
            self.use_address(given);
        }
    }

    fn call(&mut self, to: Ipv4Addr, port: u16) -> SocketHandle {
        let own = 50_000 + u16::try_from(self.sockets.iter().count()).unwrap();
        let socket = self.sockets.add(tcp_socket(4096, 4096));
        let context = self.interface.context();
        let to = IpEndpoint::new(IpAddress::Ipv4(to), port);
        let call = self.sockets.get_mut::<tcp::Socket<'_>>(socket);
        // A browser is more patient than the desk.
        call.set_timeout(None);
        call.connect(context, to, own).unwrap();
        socket
    }

    fn say(&mut self, socket: SocketHandle, text: &str) {
        let socket = self.sockets.get_mut::<tcp::Socket<'_>>(socket);
        assert_eq!(socket.send_slice(text.as_bytes()), Ok(text.len()));
    }

    fn hear(&mut self, socket: SocketHandle, text: &mut Vec<u8>) {
        let socket = self.sockets.get_mut::<tcp::Socket<'_>>(socket);
        let mut some = [0; 4096];
        if let Ok(got) = socket.recv_slice(&mut some) {
            text.extend_from_slice(&some[..got]);
        }
    }

    fn state(&self, socket: SocketHandle) -> tcp::State {
        self.sockets.get::<tcp::Socket<'_>>(socket).state()
    }
}

const START: Instant = Instant::from_ticks(1_000_000);

impl Rig {
    fn new(link: Link) -> Self {
        let mut net = Net::new(CARDS, 7, START);
        net.open_setup(link == Link::Setup, START);
        net.join_home(link == Link::Home, START);
        Self {
            net,
            link,
            guest: Guest::new(),
            now: START,
        }
    }

    /// Carries the frames, a millisecond for each round. Every `lost`th of them gets lost.
    fn go_losing(&mut self, ms: u64, lost: u64) {
        for round in 0..ms {
            self.now += millis(1);
            self.net.poll(self.now);
            self.guest.poll(self.now);
            let gets_lost = lost > 0 && round % lost == 0;
            let desk = self.net.frames(self.link).unwrap();
            while let Some(frame) = desk.front() {
                if !gets_lost {
                    self.guest.frames.push(frame);
                }
                desk.sent();
            }
            while let Some(frame) = self.guest.frames.front() {
                desk.push(frame);
                self.guest.frames.sent();
            }
        }
    }

    fn go(&mut self, ms: u64) {
        self.go_losing(ms, 0);
    }

    fn connected(link: Link) -> Self {
        let mut rig = Self::new(link);
        rig.go(2000);
        assert!(rig.guest.interface.ipv4_addr().is_some());
        rig
    }

    /// Asks for a page as a browser does, and the desk answers with `body`.
    fn visit(&mut self, to: Ipv4Addr, body: &'static str, lost: u64) -> String {
        let call = self.guest.call(to, WEB_PORT);
        self.go_losing(30, lost);
        self.guest.say(call, "GET /page?a=1 HTTP/1.1\r\nHost: ");
        self.go_losing(30, lost);
        self.guest.say(call, "192.168.7.1\r\n\r\n");
        let mut got = vec![];
        let mut asked = 0;
        for _ in 0..20_000 {
            self.go_losing(3, lost);
            if let Some(Question { request, ends }) = self.net.question(true) {
                asked += 1;
                assert_eq!((request.path(), request.field("a")), ("/page", Some("1")));
                assert_eq!(ends.local, to);
                assert_eq!(Some(ends.remote), self.guest.interface.ipv4_addr());
                let body = vec![Cow::Borrowed(body), Cow::Borrowed("end")];
                self.net
                    .answer(&Response::new(Status::Ok, "text/plain", body));
            }
            self.guest.hear(call, &mut got);
            if self.guest.state(call) == tcp::State::CloseWait {
                break;
            }
        }
        self.guest.hear(call, &mut got);
        let socket = self.guest.sockets.get_mut::<tcp::Socket<'_>>(call);
        socket.close();
        self.go(20);
        assert_eq!(asked, 1);
        String::from_utf8(got).unwrap()
    }
}

#[test]
fn the_computer_at_the_cable_gets_its_address_and_the_page() {
    let mut rig = Rig::connected(Link::Cable);
    let own = rig.guest.interface.ipv4_addr();
    assert_eq!(own, Some(Ipv4Addr::new(192, 168, 7, 2)));
    let answer = rig.visit(CABLE_ADDRESS, "hello ", 0);
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    assert!(answer.contains("Content-Length: 9\r\n") && answer.ends_with("\r\n\r\nhello end"));
}

#[test]
fn a_phone_gets_an_address_of_the_setup_network() {
    let mut rig = Rig::connected(Link::Setup);
    let own = rig.guest.interface.ipv4_addr();
    assert_eq!(own, Some(Ipv4Addr::new(192, 168, 4, 16)));
    assert!(rig.visit(SETUP_ADDRESS, "", 0).ends_with("\r\n\r\nend"));
}

/// The page is longer than every buffer, and the network of a home loses a frame now and then.
#[test]
fn a_long_page_arrives_whole_even_when_frames_get_lost() {
    let numbers: Vec<_> = (10_000..22_000).map(|i: i32| i.to_string()).collect();
    let text = numbers.concat();
    let page: &'static str = text.leak();
    for lost in [0, 7] {
        let mut rig = Rig::connected(Link::Cable);
        let answer = rig.visit(CABLE_ADDRESS, page, lost);
        let body = answer.split_once("\r\n\r\n").unwrap().1;
        assert_eq!(body.len(), page.len() + 3);
        assert!(body.starts_with(page) && body.ends_with("end"));
    }
}

/// The page asks every second, each time with a new connection.
#[test]
fn many_visits_leave_no_connection_behind() {
    let mut rig = Rig::connected(Link::Cable);
    for _ in 0..40 {
        assert!(rig.visit(CABLE_ADDRESS, "x", 0).ends_with("xend"));
    }
}

/// Browsers open connections for later and leave them, and somebody could do it on purpose.
/// One too many waits for its turn.
#[test]
fn silent_visitors_make_room_again() {
    let mut rig = Rig::connected(Link::Cable);
    let calls: Vec<_> = (0..5)
        .map(|_| rig.guest.call(CABLE_ADDRESS, WEB_PORT))
        .collect();
    rig.go(100);
    let open = |rig: &Rig, state| {
        let states = calls.iter().map(|call| rig.guest.state(*call));
        states.filter(|other| *other == state).count()
    };
    assert_eq!(open(&rig, tcp::State::Established), 4);
    assert_eq!(open(&rig, tcp::State::SynSent), 1);
    // It asks after 1, 3, 7 and 15 seconds.
    rig.go(17_000);
    assert_eq!(open(&rig, tcp::State::Established), 1);
    rig.go(9000);
    assert_eq!(open(&rig, tcp::State::Established), 0);
    assert!(rig.visit(CABLE_ADDRESS, "x", 0).ends_with("xend"));
}

#[test]
fn a_visitor_who_says_one_letter_at_a_time_makes_room_too() {
    let mut rig = Rig::connected(Link::Cable);
    let slow = rig.guest.call(CABLE_ADDRESS, WEB_PORT);
    rig.go(50);
    for letter in ["G", "E", "T", " ", "/"] {
        rig.guest.say(slow, letter);
        rig.go(1500);
    }
    assert_eq!(rig.guest.state(slow), tcp::State::Established);
    rig.guest.say(slow, "a");
    rig.go(1000);
    assert_eq!(rig.guest.state(slow), tcp::State::Closed);
}

#[test]
fn nonsense_gets_an_answer_and_no_question() {
    let mut rig = Rig::connected(Link::Cable);
    let call = rig.guest.call(CABLE_ADDRESS, WEB_PORT);
    rig.go(30);
    rig.guest.say(call, "DELETE everything\r\n\r\n");
    rig.go(100);
    assert!(rig.net.question(true).is_none());
    let mut got = vec![];
    rig.guest.hear(call, &mut got);
    assert!(got.starts_with(b"HTTP/1.1 400 Bad Request\r\n"));
}

/// Nobody in the home network may use the address of the cable, where the desk asks for no password.
#[test]
fn an_address_of_another_network_is_not_answered() {
    let mut rig = Rig::new(Link::Home);
    // A router that gives no address, but somebody who knows how the desk works.
    rig.guest
        .use_address(Ipv4Cidr::new(Ipv4Addr::new(192, 168, 7, 2), 24));
    let call = rig.guest.call(CABLE_ADDRESS, WEB_PORT);
    rig.go(3000);
    assert_eq!(rig.guest.state(call), tcp::State::SynSent);
    assert_eq!(rig.net.home_address(), None);
}

#[test]
fn the_desk_gets_an_address_of_the_router_and_tells_its_name() {
    let mut rig = Rig::new(Link::Home);
    // The router is another desk, which gives addresses.
    let mut router = Net::new(CARDS, 9, START);
    router.open_setup(true, START);
    rig.net.announce(HOST);
    let mut told = 0;
    for _ in 0..4000 {
        rig.now += millis(1);
        rig.net.poll(rig.now);
        router.poll(rig.now);
        let desk = rig.net.frames(Link::Home).unwrap();
        let other = router.frames(Link::Setup).unwrap();
        while let Some(frame) = desk.front() {
            let name = b"\x09cabbridge\x05local";
            let to_all = frame.starts_with(&[1, 0, 0x5E, 0, 0, 0xFB]);
            told += usize::from(to_all && frame.windows(name.len()).any(|part| part == name));
            other.push(frame);
            desk.sent();
        }
        while let Some(frame) = other.front() {
            desk.push(frame);
            other.sent();
        }
    }
    assert_eq!(rig.net.home_address(), Some(Ipv4Addr::new(192, 168, 4, 16)));
    assert_eq!(told, 2);
    rig.net.join_home(false, rig.now);
    assert_eq!(rig.net.home_address(), None);
}

/// As Windows asks: from a port of its own, and it wants the answer there.
#[test]
fn the_name_of_the_desk_is_answered() {
    let mut rig = Rig::connected(Link::Cable);
    let asking = rig.guest.sockets.add(udp_socket(40_000, 4, 1024));
    rig.guest.interface.join_multicast_group(GROUP).unwrap();
    let mut question = vec![0, 5, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    question.extend_from_slice(b"\x09cabbridge\x05local\x00\x00\x01\x00\x01");
    let everybody = IpEndpoint::new(IpAddress::Ipv4(GROUP), 5353);
    let socket = rig.guest.sockets.get_mut::<udp::Socket<'_>>(asking);
    socket.send_slice(&question, everybody).unwrap();
    rig.go(50);
    let socket = rig.guest.sockets.get_mut::<udp::Socket<'_>>(asking);
    let (answer, _) = socket.recv().unwrap();
    assert_eq!(answer[..2], [0, 5]);
    assert!(answer.windows(4).any(|part| part == CABLE_ADDRESS.octets()));
}

#[test]
fn one_app_is_inside_and_another_one_is_told() {
    let mut rig = Rig::connected(Link::Setup);
    let first = rig.guest.call(SETUP_ADDRESS, STREAM_PORT);
    rig.go(30);
    assert!(rig.net.stream_waits() && !rig.net.stream_open());
    rig.net.stream_accept();
    assert!(rig.net.stream_open() && !rig.net.stream_waits());
    rig.guest.say(first, "ab");
    rig.net.stream_write(b"frame\n");
    rig.go(30);
    assert_eq!(rig.net.stream_unanswered(), 0);
    assert_eq!(rig.net.stream_read(), Some(b'a'));
    assert_eq!(rig.net.stream_read(), Some(b'b'));
    assert_eq!(rig.net.stream_read(), None);
    let mut got = vec![];
    rig.guest.hear(first, &mut got);
    assert_eq!(got, b"frame\n");

    let second = rig.guest.call(SETUP_ADDRESS, STREAM_PORT);
    rig.go(30);
    assert!(rig.net.stream_waits());
    rig.net.stream_refuse(b"busy\n");
    rig.go(30);
    got.clear();
    rig.guest.hear(second, &mut got);
    assert_eq!(got, b"busy\n");
    assert!(rig.net.stream_open() && !rig.net.stream_waits());

    // The first one hangs up. Nobody confirms anything any more, and the next one takes its place.
    let socket = rig.guest.sockets.get_mut::<tcp::Socket<'_>>(first);
    socket.close();
    let socket = rig.guest.sockets.get_mut::<tcp::Socket<'_>>(second);
    socket.close();
    rig.go(30);
    assert!(!rig.net.stream_open());
    let third = rig.guest.call(SETUP_ADDRESS, STREAM_PORT);
    rig.go(30);
    rig.net.stream_accept();
    assert!(rig.net.stream_open());
    rig.net.stream_close();
    rig.go(30);
    assert_eq!(rig.guest.state(third), tcp::State::CloseWait);
}
