//! What core 0 uses.

use crate::panel::Panel;
use crate::pins::{self, Pulse, now};
use crate::radio::{Joined, Radio};
use crate::usb::{self, Cable};
use crate::{flash, memory, sdk};
use alloc::vec::Vec;
use dragon_bridge_firmware::config::{Config, Layout};
use dragon_bridge_firmware::hardware::{Pin, desk};
use dragon_bridge_firmware::health::Restart;
use dragon_bridge_firmware::net::{Cards, Link, Net};
use dragon_bridge_firmware::picture::{Area, BUFFER};
use dragon_bridge_firmware::platform::{Memory, Platform, RadioLink, Slot, Tone};
use dragon_bridge_firmware::settings::Image;
use dragon_bridge_firmware::shared::{Exchange, Shared};
use dragon_bridge_firmware::sound::level;
use dragon_bridge_firmware::time::Instant;
use dragon_bridge_firmware::units::Percent;
use dragon_bridge_firmware::wifi::WifiNetwork;
use spin::Mutex;

/// What both cores know.
static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

#[derive(Debug, Clone, Copy)]
pub struct Memo;

impl Memo {
    pub fn renew(config: &Config) {
        *SHARED.lock() = Some(Shared::new(config));
    }
}

impl Exchange for Memo {
    fn with<R>(&self, work: impl FnOnce(&mut Shared) -> R) -> R {
        let mut shared = SHARED.lock();
        work(shared.get_or_insert_with(|| Shared::new(&Config::default())))
    }
}

/// Only the desk has them.
struct DeskParts {
    panel: Panel,
    buzzer: Pulse,
    light: Pulse,
}

pub struct Pico {
    memo: Memo,
    restarted: Restart,
    parts: Option<DeskParts>,
    radio: Radio,
    cable: Cable,
    net: Net,
}

pub fn random() -> u32 {
    // SAFETY: the SDK collects the noise.
    unsafe { sdk::get_rand_32() }
}

/// Before the watchdog starts: that changes the answer.
fn restarted() -> Restart {
    // SAFETY: only reads registers.
    let by_watchdog = unsafe { sdk::watchdog_enable_caused_reboot() };
    // SAFETY: as above.
    let by_timer = unsafe { sdk::board_reset_by_timer() };
    // SAFETY: as above.
    let reset = unsafe { sdk::board_reset() };
    let had = |bits: sdk::BoardReset::Type| reset & bits != 0;
    if by_watchdog {
        Restart::Watchdog
    } else if by_timer {
        Restart::Software
    } else if had(sdk::BoardReset::RESET_POWER_ON) {
        Restart::PowerOn
    } else if had(sdk::BoardReset::RESET_RUN_PIN) {
        Restart::RunPin
    } else if had(sdk::BoardReset::RESET_DEBUGGER) {
        Restart::Debugger
    } else if had(sdk::BoardReset::RESET_GLITCH) {
        Restart::Glitch
    } else if had(sdk::BoardReset::RESET_BROWNOUT) {
        Restart::Brownout
    } else {
        Restart::Unknown
    }
}

impl Pico {
    pub fn new() -> Self {
        let restarted = restarted();
        let radio = Radio::new();
        let [home, setup] = radio.cards();
        let cards = Cards {
            cable: usb::ends().desk,
            home,
            setup,
        };
        let seed = u64::from(random()) << 32 | u64::from(random());
        Self {
            memo: Memo,
            restarted,
            parts: None,
            radio,
            cable: Cable::new(now()),
            net: Net::new(cards, seed, now()),
        }
    }

    /// The pins of the other layout belong to buttons.
    pub fn set_up(&mut self, layout: Layout) {
        if layout == Layout::Platform {
            self.parts = Some(DeskParts {
                buzzer: Pulse::new(desk::BUZZER, 8),
                light: Pulse::new(desk::SCREEN_LIGHT, 1),
                panel: Panel::new(),
            });
        }
    }

    pub const fn net(&mut self) -> &mut Net {
        &mut self.net
    }

    /// Carries what the networks have for each other. As often as possible.
    pub fn work(&mut self) {
        let now = now();
        let Self {
            radio, net, cable, ..
        } = self;
        radio.work();
        net.join_home(radio.joined() == Joined::Yes, now);
        Radio::receive(|link, frame| {
            if let Some(frames) = net.frames(link) {
                frames.push(frame);
            }
        });
        net.poll(now);
        for link in [Link::Home, Link::Setup] {
            if let Some(frames) = net.frames(link) {
                radio.send(link, frames);
            }
        }
        if let Some(frames) = net.frames(Link::Cable) {
            cable.carry(frames, now);
        }
    }
}

impl Platform for Pico {
    type Shared = Memo;
    #[cfg(feature = "radio")]
    const NAME: &'static str = "Pico 2 W";
    #[cfg(not(feature = "radio"))]
    const NAME: &'static str = "Pico 2";
    const HAS_RADIO: bool = cfg!(feature = "radio");

    fn shared(&self) -> &Memo {
        &self.memo
    }

    fn now(&self) -> Instant {
        now()
    }

    fn random(&mut self) -> u32 {
        random()
    }

    fn high(&self, pin: Pin) -> bool {
        pins::high(pin)
    }

    fn memory(&self) -> Memory {
        memory::memory()
    }

    fn restarted(&self) -> Restart {
        self.restarted
    }

    fn load(&self, slot: Slot) -> Image {
        flash::load(slot)
    }

    fn store(&mut self, slot: Slot, image: &Image) -> bool {
        flash::store(slot, image)
    }

    fn status_lamp(&mut self, on: bool) {
        self.radio.lamp(on);
    }

    fn tone(&mut self, tone: Option<Tone>) {
        let Some(DeskParts { buzzer, .. }) = self.parts else {
            return;
        };
        match tone {
            None => buzzer.set(1, 0),
            Some(Tone { hz, volume }) => {
                let period = buzzer.period(u32::from(hz));
                buzzer.set(period, level(period, volume));
            }
        }
    }

    fn screen_light(&mut self, brightness: Percent) {
        if let Some(DeskParts { light, .. }) = self.parts {
            // Above what an ear hears.
            let period = light.period(25_000);
            light.set(period, period * u32::from(brightness.get()) / 100);
        }
    }

    fn picture_part(&mut self) -> Option<&mut [u16; BUFFER]> {
        self.parts.as_mut()?.panel.part()
    }

    fn send_part(&mut self, area: Area) {
        if let Some(parts) = &mut self.parts {
            parts.panel.send(area);
        }
    }

    fn cable_open(&self) -> bool {
        usb::is_open()
    }

    fn cable_read(&mut self) -> Option<u8> {
        usb::read()
    }

    fn cable_room(&self) -> usize {
        usb::room()
    }

    fn cable_write(&mut self, data: &[u8]) {
        usb::write(data);
    }

    fn own_socket_powered(&mut self) -> bool {
        self.radio.five_volts()
    }

    fn join_computer(&mut self, join: bool) {
        usb::join(join);
    }

    fn stream_waits(&mut self) -> bool {
        self.net.stream_waits()
    }

    fn stream_refuse(&mut self, line: &[u8]) {
        self.net.stream_refuse(line);
    }

    fn stream_accept(&mut self) {
        self.net.stream_accept();
    }

    fn stream_open(&self) -> bool {
        self.net.stream_open()
    }

    fn stream_read(&mut self) -> Option<u8> {
        self.net.stream_read()
    }

    fn stream_unanswered(&self) -> usize {
        self.net.stream_unanswered()
    }

    fn stream_write(&mut self, data: &[u8]) {
        self.net.stream_write(data);
    }

    fn stream_close(&mut self) {
        self.net.stream_close();
    }

    /// Both networks have an interface of their own, so the one of the desk stays by itself.
    fn radio_join(&mut self, name: &[u8], password: &str, _: bool) {
        self.net.join_home(false, now());
        self.radio.join(name, password);
    }

    fn radio_leave(&mut self) {
        self.radio.leave();
    }

    fn radio_link(&self) -> RadioLink {
        match self.radio.joined() {
            Joined::No(why) => why,
            Joined::Yes => self
                .net
                .home_address()
                .map_or(RadioLink::Down, RadioLink::Up),
        }
    }

    fn radio_strength(&mut self) -> i32 {
        self.radio.strength()
    }

    fn radio_search(&mut self) {
        self.radio.search();
    }

    fn radio_found(&mut self) -> Option<Vec<WifiNetwork>> {
        self.radio.found()
    }

    fn radio_open_setup(&mut self, name: &str, password: &str) -> bool {
        self.radio.leave();
        let opens = self.radio.open_setup(name, password);
        self.net.open_setup(opens, now());
        opens
    }

    fn radio_announce(&mut self, name: &str) {
        Radio::hear_names();
        self.net.announce(name);
    }
}
