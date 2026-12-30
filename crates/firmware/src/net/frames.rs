//! Ethernet frames on their way between the board and the network code.

use super::WEB_PORT;
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::time::Instant;
use smoltcp::wire::{EthernetFrame, EthernetProtocol, IpProtocol, Ipv4Packet, TcpPacket};

/// Including the Ethernet header.
pub const FRAME: usize = 1514;
/// Waiting ones in each direction. The other end sends a lost one again.
const WAITING: usize = 4;

#[derive(Debug, Default)]
pub struct Frames {
    incoming: VecDeque<Vec<u8>>,
    outgoing: VecDeque<Vec<u8>>,
    /// No connection to the web server is free.
    full: bool,
}

/// Whether a frame asks for a new connection to the web server.
fn knocks(frame: &[u8]) -> bool {
    let Ok(frame) = EthernetFrame::new_checked(frame) else {
        return false;
    };
    let Ok(packet) = Ipv4Packet::new_checked(frame.payload()) else {
        return false;
    };
    let is_tcp =
        frame.ethertype() == EthernetProtocol::Ipv4 && packet.next_header() == IpProtocol::Tcp;
    is_tcp
        && TcpPacket::new_checked(packet.payload())
            .is_ok_and(|part| part.syn() && part.dst_port() == WEB_PORT)
}

impl Frames {
    /// A browser that is turned away shows a page without its styles. One that hears nothing asks again after a second.
    pub const fn keep_waiting(&mut self, full: bool) {
        self.full = full;
    }

    pub fn push(&mut self, frame: &[u8]) {
        if self.incoming.len() < WAITING && frame.len() <= FRAME {
            self.incoming.push_back(frame.into());
        }
    }

    /// The next one to be sent.
    pub fn front(&self) -> Option<&[u8]> {
        self.outgoing.front().map(Vec::as_slice)
    }

    pub fn sent(&mut self) {
        self.outgoing.pop_front();
    }

    /// Nobody listens any more: drops what waits to be sent.
    pub fn forget(&mut self) {
        self.outgoing.clear();
    }
}

pub struct Got(Vec<u8>);

impl RxToken for Got {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(&self.0)
    }
}

pub struct Room<'a>(&'a mut VecDeque<Vec<u8>>);

impl TxToken for Room<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        let mut frame = alloc::vec![0; len];
        let result = f(&mut frame);
        self.0.push_back(frame);
        result
    }
}

impl Device for Frames {
    type RxToken<'a> = Got;
    type TxToken<'a> = Room<'a>;

    fn receive(&mut self, now: Instant) -> Option<(Got, Room<'_>)> {
        // An answer needs room too.
        if self.outgoing.len() >= WAITING {
            return None;
        }
        let mut frame = self.incoming.pop_front()?;
        while self.full && knocks(&frame) {
            frame = self.incoming.pop_front()?;
        }
        let frame = Got(frame);
        Some((frame, self.transmit(now)?))
    }

    fn transmit(&mut self, _: Instant) -> Option<Room<'_>> {
        (self.outgoing.len() < WAITING).then_some(Room(&mut self.outgoing))
    }

    fn capabilities(&self) -> DeviceCapabilities {
        let mut all = DeviceCapabilities::default();
        all.medium = Medium::Ethernet;
        all.max_transmission_unit = FRAME;
        all.max_burst_size = Some(WAITING);
        all
    }
}
