//! The Pico 2 has no radio, only the lamp and the 5 V pin that hang on it on the Pico 2 W.

use crate::{pins, sdk};
use alloc::vec::Vec;
use dragon_bridge_firmware::hardware::Pin;
use dragon_bridge_firmware::net::{Frames, Link};
use dragon_bridge_firmware::platform::RadioLink;
use dragon_bridge_firmware::wifi::WifiNetwork;

const LAMP: Pin = Pin(25);
const FIVE_VOLTS: Pin = Pin(24);

pub struct Radio;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    Yes,
    No(RadioLink),
}

#[expect(
    clippy::unnecessary_wraps,
    clippy::unused_self,
    reason = "the same calls as on the Pico 2 W"
)]
impl Radio {
    pub fn new() -> Self {
        pins::output(LAMP, false);
        // The board has a divider there, so it needs no pull.
        // SAFETY: the pin belongs to the board itself.
        unsafe { sdk::gpio_init(u32::from(FIVE_VOLTS.0)) };
        Self
    }

    pub const fn cards(&self) -> [[u8; 6]; 2] {
        [[0; 6]; 2]
    }

    pub const fn work(&self) {}

    pub fn lamp(&self, on: bool) {
        pins::set(LAMP, on);
    }

    pub fn five_volts(&self) -> bool {
        pins::high(FIVE_VOLTS)
    }

    pub const fn join(&self, _: &[u8], _: &str) {}

    pub const fn leave(&self) {}

    pub const fn joined(&self) -> Joined {
        Joined::No(RadioLink::Down)
    }

    pub const fn hear_names() {}

    pub const fn strength(&self) -> i32 {
        0
    }

    pub const fn search(&mut self) {}

    pub const fn found(&self) -> Option<Vec<WifiNetwork>> {
        Some(Vec::new())
    }

    pub const fn open_setup(&self, _: &str, _: &str) -> bool {
        false
    }

    pub fn receive(_: impl FnMut(Link, &[u8])) {}

    pub const fn send(&self, _: Link, _: &mut Frames) {}
}
