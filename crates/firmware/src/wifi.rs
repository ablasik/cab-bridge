//! Wi-Fi: what the settings page shows, and who gets in.

use crate::protocol;
use alloc::string::String;
use alloc::vec::Vec;
use core::net::Ipv4Addr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiNetwork {
    pub name: String,
    /// dBm
    pub rssi: i32,
    pub open: bool,
}

/// Signal as 1 to 4 bars.
pub const fn bars(rssi: i32) -> u8 {
    match rssi {
        -55.. => 4,
        -65.. => 3,
        -75.. => 2,
        _ => 1,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiProblem {
    WrongPassword,
    NotFound,
    NoAnswer,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum WifiState {
    #[default]
    Off,
    Joining,
    Connected {
        address: String,
        rssi: i32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub problem: WifiProblem,
    pub name: String,
}

/// Of a board with Wi-Fi.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WifiView {
    pub state: WifiState,
    /// The desk's own network is on, to enter the home network from a phone.
    pub setup: bool,
    pub scanning: bool,
    /// Network in use or being tried.
    pub name: String,
    /// The last network that was tried.
    pub failed: Option<Failure>,
    pub found: Vec<WifiNetwork>,
}

/// The networks as a phone lists them: every name once, the strongest first, hidden ones left out. Only eight: the page
/// with all of them has to fit into the memory beside the picture of the display.
pub fn tidy(mut all: Vec<WifiNetwork>) -> Vec<WifiNetwork> {
    all.sort_unstable_by_key(|network| core::cmp::Reverse(network.rssi));
    let mut out: Vec<WifiNetwork> = Vec::new();
    for network in all {
        let known = out.iter().any(|other| other.name == network.name);
        if !network.name.is_empty() && !known && out.len() < 8 {
            out.push(network);
        }
    }
    out
}

fn same_net(a: Ipv4Addr, b: Ipv4Addr) -> bool {
    a.octets().iter().take(3).eq(b.octets().iter().take(3))
}

/// Whether a request came over a network of the desk itself, the USB cable or its setup network, and not over the home
/// network. The stack also answers there to the address the desk has in the other one, so both ends count. `own` is the
/// desk in that network and `home` its address in the home network.
pub fn own_network(
    own: Ipv4Addr,
    local: Ipv4Addr,
    remote: Ipv4Addr,
    home: Option<Ipv4Addr>,
) -> bool {
    local == own && same_net(remote, own) && !home.is_some_and(|home| same_net(home, own))
}

/// Whether an Ethernet packet is sent to this address.
pub fn is_for(address: Ipv4Addr, packet: &[u8]) -> bool {
    packet.get(12..14) == Some(&[0x08, 0x00]) && packet.get(30..34) == Some(&address.octets())
}

/// The comparison runs to the end, so that the time does not tell how much was right. An empty key fits nothing.
pub fn same_key(key: &[u8], given: &[u8]) -> bool {
    if key.is_empty() || key.len() != given.len() {
        return false;
    }
    let wrong = key
        .iter()
        .zip(given)
        .fold(0, |wrong, (a, b)| wrong | (a ^ b));
    core::hint::black_box(wrong) == 0
}

/// The first line on port 7070 has to be $W,<key>. Until then the desk sends nothing and does nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Door {
    #[default]
    Waiting,
    Open,
    Refused,
}

#[derive(Debug, Clone, Default)]
pub struct StreamDoor {
    line: heapless::Vec<u8, 39>,
    door: Door,
}

impl StreamDoor {
    pub fn close(&mut self) {
        *self = Self::default();
    }

    pub const fn is(&self) -> Door {
        self.door
    }

    pub fn feed(&mut self, byte: u8, key: &str) -> Door {
        if self.door != Door::Waiting {
            return self.door;
        }
        if byte != b'\n' {
            if self.line.push(byte).is_err() {
                self.door = Door::Refused;
            }
            return self.door;
        }
        let right = protocol::line(format_args!("$W,{key}"));
        let right = right.as_ref().and_then(|line| line.strip_suffix('\n'));
        let open =
            !key.is_empty() && right.is_some_and(|right| same_key(right.as_bytes(), &self.line));
        self.door = if open { Door::Open } else { Door::Refused };
        self.door
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::borrow::ToOwned;
    use alloc::format;

    const USB: Ipv4Addr = Ipv4Addr::new(192, 168, 7, 1);
    const HOME: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 23);

    #[test]
    fn only_the_own_networks_need_no_password() {
        let pc = Ipv4Addr::new(192, 168, 7, 2);
        let other = Ipv4Addr::new(192, 168, 1, 5);
        assert!(own_network(USB, USB, pc, Some(HOME)));
        assert!(own_network(USB, USB, pc, None));
        assert!(
            !own_network(USB, HOME, other, Some(HOME)),
            "over the home network"
        );
        assert!(
            !own_network(USB, USB, other, Some(HOME)),
            "the same, to the address on the cable"
        );
        let same_numbers = Some(Ipv4Addr::new(192, 168, 7, 40));
        assert!(!own_network(USB, USB, pc, same_numbers));
    }

    #[test]
    fn a_packet_for_the_cable_is_seen() {
        let mut packet = [0; 60];
        packet[12] = 8;
        packet[30..34].copy_from_slice(&USB.octets());
        assert!(is_for(USB, &packet) && !is_for(HOME, &packet) && !is_for(USB, &packet[..33]));
        packet[13] = 6; // ARP
        assert!(!is_for(USB, &packet));
    }

    fn say(line: &str, key: &str) -> Door {
        let mut door = StreamDoor::default();
        for byte in line.bytes() {
            door.feed(byte, key);
        }
        door.is()
    }

    #[test]
    fn the_door_opens_for_the_right_line_only() {
        let key = "abcdefghjkmn";
        let right = protocol::line(format_args!("$W,{key}")).unwrap();
        assert_eq!(say(right.as_str(), key), Door::Open);
        assert_eq!(say(right.as_str(), "abcdefghjkmm"), Door::Refused);
        assert_eq!(say(right.as_str(), ""), Door::Refused);
        assert_eq!(say("$W,abcdefghjkmn\n", key), Door::Refused);
        assert_eq!(say("$W,abc", key), Door::Waiting);
        let empty = protocol::line(format_args!("$W,")).unwrap();
        assert_eq!(
            say(empty.as_str(), ""),
            Door::Refused,
            "no password yet: nobody gets in"
        );
        assert_eq!(say("GET / HTTP/1.1\r\n", key), Door::Refused);
        let long = "a line without an end that is longer than any password";
        assert_eq!(say(long, key), Door::Refused);
    }

    #[test]
    fn networks_are_listed_once_and_the_strongest_first() {
        let net = |name: &str, rssi| WifiNetwork {
            name: name.to_owned(),
            rssi,
            open: false,
        };
        let found = tidy(alloc::vec![
            net("far", -80),
            net("", -30),
            net("far", -90),
            net("near", -50)
        ]);
        assert_eq!(found, [net("near", -50), net("far", -80)]);
        let many = tidy((0..20).map(|i| net(&format!("net{i}"), -90 + i)).collect());
        assert_eq!((many.len(), many[0].name.as_str()), (8, "net19"));
        assert_eq!([bars(-50), bars(-60), bars(-70), bars(-90)], [4, 3, 2, 1]);
    }
}
