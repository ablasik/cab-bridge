//! What the controller notes about itself while it runs, for the diagnosis page.

use crate::buttons::Buttons;
use crate::config::LEVERS;
use crate::lever::{Raw, Source};
use crate::supply::PortRegisters;
use crate::time::{Duration, Instant, micros, seconds, since};
use bitflags::{Flags, bitflags};

bitflags! {
    /// STATUS of the AS5600.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct MagnetStatus: u8 {
        const TOO_STRONG = 0x08;
        const TOO_WEAK = 0x10;
        const DETECTED = 0x20;
        const _ = !0;
    }

    /// The knobs as contacts.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct KnobContacts: u8 {
        const MENU_A = 1 << 0;
        const MENU_B = 1 << 1;
        const MENU_PUSH = 1 << 2;
        const LIGHT_A = 1 << 3;
        const LIGHT_B = 1 << 4;
        const LIGHT_PUSH = 1 << 5;
    }
}

/// The raw readings of one lever sensor.
#[derive(Debug, Clone, Copy, Default)]
pub struct LeverWatch {
    last: Option<Raw>,
    /// Distance travelled since the start, and its ends, in raw steps.
    at: i32,
    low: i32,
    high: i32,
    /// The same since the second began.
    window_low: i32,
    window_high: i32,
    began: Option<Instant>,
    /// Spread within the quietest second since the start.
    quiet: Option<i32>,
    reads: u32,
    lost: u32,
    magnet: MagnetStatus,
}

impl LeverWatch {
    const WINDOW: Duration = seconds(1);

    pub const fn travel(&self) -> i32 {
        self.high - self.low
    }

    pub const fn quiet(&self) -> Option<i32> {
        self.quiet
    }

    pub const fn magnet(&self) -> MagnetStatus {
        self.magnet
    }

    pub const fn set_magnet(&mut self, status: MagnetStatus) {
        self.magnet = status;
    }

    pub const fn lose(&mut self) {
        self.lost += 1;
    }

    /// More failed readings than one in `most`.
    pub const fn loses(&self, most: u32) -> bool {
        self.lost > 10 && self.lost > self.reads / most
    }

    pub fn add(&mut self, source: Source, raw: Raw, now: Instant) {
        let began = *self.began.get_or_insert(now);
        self.at += self.last.map_or(0, |last| source.steps(last, raw));
        self.last = Some(raw);
        self.reads += 1;
        self.low = self.low.min(self.at);
        self.high = self.high.max(self.at);
        self.window_low = self.window_low.min(self.at);
        self.window_high = self.window_high.max(self.at);
        if since(now, began) < Self::WINDOW {
            return;
        }
        let noise = self.window_high - self.window_low;
        self.quiet = Some(self.quiet.map_or(noise, |quiet| quiet.min(noise)));
        self.window_low = self.at;
        self.window_high = self.at;
        self.began = Some(now);
    }
}

/// Which contacts ever closed and opened again, and which do not open.
#[derive(Debug, Clone, Copy, Default)]
pub struct PressWatch<Contacts> {
    pressed: Contacts,
    worked: Contacts,
    stuck: Contacts,
    /// Closed since then without a break.
    held: Contacts,
    began: Option<Instant>,
}

impl<Contacts: Flags + Copy> PressWatch<Contacts> {
    const STUCK: Duration = seconds(10);

    pub const fn worked(&self) -> Contacts {
        self.worked
    }

    pub const fn stuck(&self) -> Contacts {
        self.stuck
    }

    pub fn update(&mut self, closed: Contacts, now: Instant) {
        self.worked.insert(self.pressed.difference(closed));
        self.pressed = closed;
        self.held = self.held.intersection(closed);
        self.stuck = self.stuck.intersection(closed);
        match self.began {
            Some(began) if since(now, began) < Self::STUCK => {}
            Some(_) => {
                self.stuck = self.held;
                self.held = closed;
                self.began = Some(now);
            }
            None => {
                self.held = closed;
                self.began = Some(now);
            }
        }
    }
}

/// Rounds of a core in the last full second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rounds {
    pub average: Duration,
    pub longest: Duration,
    /// Rounds in a second.
    pub rate: u32,
}

/// How long the rounds of a core take.
#[derive(Debug, Clone, Copy)]
pub struct LoopWatch {
    last: Option<Rounds>,
    /// Since the start.
    worst: Duration,
    longest: Duration,
    sum: Duration,
    count: u32,
    began: Option<Instant>,
}

impl Default for LoopWatch {
    fn default() -> Self {
        Self {
            last: None,
            worst: micros(0),
            longest: micros(0),
            sum: micros(0),
            count: 0,
            began: None,
        }
    }
}

impl LoopWatch {
    pub const fn last(&self) -> Option<Rounds> {
        self.last
    }

    pub const fn worst(&self) -> Duration {
        self.worst
    }

    pub fn add(&mut self, round: Duration, now: Instant) {
        let began = *self.began.get_or_insert(now);
        self.sum += round;
        self.count += 1;
        self.longest = self.longest.max(round);
        self.worst = self.worst.max(round);
        let passed = since(now, began);
        if passed < seconds(1) {
            return;
        }
        let rate = u64::from(self.count) * seconds(1).as_ticks() / passed.as_ticks();
        self.last = Some(Rounds {
            average: micros(self.sum.as_ticks() / u64::from(self.count)),
            longest: self.longest,
            rate: u32::try_from(rate).unwrap_or(u32::MAX),
        });
        *self = Self {
            last: self.last,
            worst: self.worst,
            began: Some(now),
            ..Self::default()
        };
    }
}

/// Answers of the I2C bus to every address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BusScan {
    answers: u128,
    sda_low: bool,
    scl_low: bool,
}

impl BusScan {
    /// The others are reserved.
    pub const FIRST: u8 = 0x08;
    pub const LAST: u8 = 0x77;

    pub const fn has(&self, address: u8) -> bool {
        !self.held() && self.answers >> (address & 127) & 1 == 1
    }

    pub const fn sda_low(&self) -> bool {
        self.sda_low
    }

    /// A line stayed at 0 V: every address would seem to answer.
    pub const fn hold_sda(&mut self) {
        self.sda_low = true;
    }

    pub const fn hold_scl(&mut self) {
        self.scl_low = true;
    }

    pub const fn held(&self) -> bool {
        self.sda_low || self.scl_low
    }

    pub const fn set(&mut self, address: u8) {
        self.answers |= 1 << (address & 127);
    }
}

/// From core 1.
#[derive(Debug, Clone, Copy, Default)]
pub struct Health {
    pub bus: Option<BusScan>,
    pub levers: [LeverWatch; LEVERS],
    pub buttons: PressWatch<Buttons>,
    pub knobs: PressWatch<KnobContacts>,
    pub rounds: LoopWatch,
    pub port: PortRegisters,
    /// The one a test lights.
    pub lamp: Option<Buttons>,
}

/// Why the Pico started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Restart {
    #[default]
    Unknown,
    PowerOn,
    RunPin,
    Software,
    Watchdog,
    Debugger,
    Glitch,
    Brownout,
}

/// From core 0.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemHealth {
    pub rounds: LoopWatch,
    pub free_memory: usize,
    pub memory: usize,
    pub restart: Restart,
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(ms: u64) -> Instant {
        Instant::from_ticks(ms * 1000)
    }

    /// Noise is the quietest second, so a hand on the lever does no harm. The way crosses the wrap at 4095/0.
    #[test]
    fn noise_is_that_of_the_quietest_second() {
        let mut watch = LeverWatch::default();
        for ms in 0..1500_u16 {
            watch.add(Source::Angle, Raw((4000 + ms / 4) & 4095), at(ms.into()));
        }
        assert!(watch.quiet().unwrap() > 200);
        assert_eq!(watch.travel(), 374);
        for ms in 1500..4500_u16 {
            watch.add(Source::Angle, Raw(278 + ms % 2), at(ms.into()));
        }
        assert_eq!(watch.quiet(), Some(1));
    }

    #[test]
    fn a_contact_works_once_it_closed_and_opened() {
        let (a, b) = (KnobContacts::MENU_A, KnobContacts::MENU_B);
        let none = KnobContacts::empty();
        let mut press = PressWatch::default();
        (0..9000).for_each(|ms| press.update(a | b, at(ms)));
        assert_eq!([press.worked(), press.stuck()], [none, none]);
        (9000..21000).for_each(|ms| press.update(b, at(ms)));
        assert_eq!([press.worked(), press.stuck()], [a, b]);
        press.update(none, at(21000));
        assert_eq!([press.worked(), press.stuck()], [a | b, none]);
    }

    #[test]
    fn rounds_are_counted_for_a_second() {
        let mut watch = LoopWatch::default();
        for ms in 0..=1000 {
            watch.add(micros(if ms == 500 { 900 } else { 100 }), at(ms));
        }
        let first = watch.last().unwrap();
        assert_eq!([first.average, first.longest], [micros(100), micros(900)]);
        assert_eq!(first.rate, 1001);
        (1001..=2000).for_each(|ms| watch.add(micros(100), at(ms)));
        assert_eq!(
            [watch.last().unwrap().longest, watch.worst()],
            [micros(100), micros(900)]
        );
    }
}
