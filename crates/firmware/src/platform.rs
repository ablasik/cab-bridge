//! What core 0 needs from the board it runs on: the Pico, or the computer of the virtual desk.

use crate::hardware::Pin;
use crate::health::Restart;
use crate::picture::{Area, BUFFER};
use crate::settings::Image;
use crate::shared::Exchange;
use crate::time::Instant;
use crate::units::Percent;
use crate::wifi::{WifiNetwork, WifiProblem};
use alloc::vec::Vec;
use core::net::Ipv4Addr;

/// The settings are written to these in turn: when the power fails during a save, the other copy is still there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Slot {
    #[default]
    First,
    Second,
}

impl Slot {
    pub const BOTH: [Self; 2] = [Self::First, Self::Second];

    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

/// Bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Memory {
    pub free: usize,
    pub all: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tone {
    pub hz: u16,
    pub volume: Percent,
}

/// The connection to the home network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioLink {
    /// Not joined, or still trying.
    Down,
    Failed(WifiProblem),
    Up(Ipv4Addr),
}

pub trait Platform {
    type Shared: Exchange;
    /// Name of the board, for the page.
    const NAME: &'static str;
    const HAS_RADIO: bool;

    fn shared(&self) -> &Self::Shared;
    fn now(&self) -> Instant;
    fn random(&mut self) -> u32;
    fn high(&self, pin: Pin) -> bool;
    fn memory(&self) -> Memory;
    /// Why the Pico started.
    fn restarted(&self) -> Restart;

    // ---- Flash
    fn load(&self, slot: Slot) -> Image;
    /// Core 1 stands still meanwhile. False when the flash holds something else afterwards.
    fn store(&mut self, slot: Slot, image: &Image) -> bool;

    // ---- What the driver sees and hears
    /// The lamp on the Pico itself.
    fn status_lamp(&mut self, on: bool);
    fn tone(&mut self, tone: Option<Tone>);
    fn screen_light(&mut self, brightness: Percent);
    /// Room for the next part of the picture. Nothing while the one before is on its way.
    fn picture_part(&mut self) -> Option<&mut [u16; BUFFER]>;
    /// Sends what was put into `picture_part`, without waiting for it.
    fn send_part(&mut self, area: Area);

    // ---- The cable
    /// A program has opened the serial port.
    fn cable_open(&self) -> bool;
    fn cable_read(&mut self) -> Option<u8>;
    /// Bytes that can be written now.
    fn cable_room(&self) -> usize;
    fn cable_write(&mut self, data: &[u8]);
    /// 5 V in the socket of the Pico itself.
    fn own_socket_powered(&mut self) -> bool;
    /// A device with its own supply may pull up a data line only while a computer is there.
    fn join_computer(&mut self, join: bool);

    // ---- The stream of CabBridge over the network, one at a time
    /// A visitor waits at the door.
    fn stream_waits(&mut self) -> bool;
    /// Tells the one at the door something and closes it.
    fn stream_refuse(&mut self, line: &[u8]);
    /// Lets the one at the door in, in place of the one before.
    fn stream_accept(&mut self);
    fn stream_open(&self) -> bool;
    fn stream_read(&mut self) -> Option<u8>;
    /// Bytes that were sent and not confirmed yet.
    fn stream_unanswered(&self) -> usize;
    fn stream_write(&mut self, data: &[u8]);
    /// What was written before still goes out.
    fn stream_close(&mut self);

    // ---- Radio
    /// The network of the desk itself stays while `with_setup`, so the phone sees the result.
    fn radio_join(&mut self, name: &[u8], password: &str, with_setup: bool);
    fn radio_leave(&mut self);
    fn radio_link(&self) -> RadioLink;
    /// dBm
    fn radio_strength(&mut self) -> i32;
    fn radio_search(&mut self);
    /// Nothing while it is still looking.
    fn radio_found(&mut self) -> Option<Vec<WifiNetwork>>;
    /// The network of the desk itself. False when it does not start.
    fn radio_open_setup(&mut self, name: &str, password: &str) -> bool;
    /// Answers to `cabbridge.local` in the home network.
    fn radio_announce(&mut self, name: &str);
}
