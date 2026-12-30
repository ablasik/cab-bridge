//! What the charger offers, and what the desk may take from it.

use crate::time::{Duration, Instant, millis, seconds, since};
use crate::units::{Milliamps, Millivolts, Watts};
use bitflags::bitflags;

/// Voltage at the USB-C socket from the voltage on the pin, behind 68k and 10k.
pub const fn vbus_from_pin(pin: Millivolts) -> Millivolts {
    Millivolts(pin.0 * 78 / 10)
}

/// 20 V at the socket: 5 % of the charger, 1 V of a long cable, 4 % of the reading.
pub const VBUS_MIN: Millivolts = Millivolts(17_000);
pub const VBUS_MAX: Millivolts = Millivolts(22_000);

/// Bits 10 to 19 of a Power Delivery object: the current of a request in 10 mA, the voltage of a profile in 50 mV.
fn pd_field(object: [u8; 4]) -> i32 {
    let bits = u32::from_le_bytes(object) >> 10 & 0x3FF;
    bits.cast_signed()
}

/// What the STUSB4500 knows about the port, and what it asks for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PortRegisters {
    /// 0x0E to 0x11, `PORT_STATUS` to `CC_STATUS`.
    pub status: [u8; 4],
    /// 0x29, state of the Power Delivery policy engine.
    pub policy: u8,
    /// 0x91 to 0x94, the last request to the charger.
    pub request: [u8; 4],
    /// 0x70, how many profiles it uses.
    pub profiles: u8,
    /// 0x89 to 0x8C, the second profile.
    pub second: [u8; 4],
}

impl PortRegisters {
    /// It asks for 20 V and, if the charger has none, for 5 V. A new one also takes 15 V.
    pub fn is_set_up(&self) -> bool {
        self.profiles & 7 == 2 && pd_field(self.second) * 50 == 20_000
    }

    pub const fn attached(&self) -> bool {
        let [port, ..] = self.status;
        port & 1 == 1
    }

    /// A Power Delivery contract is in force: the states "ready" and "ready, sending".
    pub const fn contract(&self) -> bool {
        self.attached() && matches!(self.policy, 0x18 | 0x19)
    }

    /// Current the charger gives. Our settings make the chip ask for all it has, so the request holds it.
    pub fn current(&self) -> Milliamps {
        if self.contract() {
            Milliamps(pd_field(self.request) * 10)
        } else {
            Milliamps::default()
        }
    }

    pub fn full_power(&self, vbus: Millivolts) -> bool {
        self.is_set_up() && self.current() >= NEEDED && (VBUS_MIN..=VBUS_MAX).contains(&vbus)
    }
}

bitflags! {
    /// Pins of the TCA9534A on the main board, all inputs.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct BoardPins: u8 {
        /// The 12 V converter works.
        const LAMP_VOLTS = 1 << 1;
        /// Low = the switch of the lamps limits the current, or it feeds no lamp.
        const LAMPS_FINE = 1 << 3;
        /// 5 V at the socket DATA.
        const COMPUTER = 1 << 4;
        /// The 5 V converter, which feeds the Pico, holds its voltage.
        const FIVE_VOLTS = 1 << 5;
        const _ = !0;
    }
}

/// A short of the lamp supply. The switch reports the same when it feeds less than 20 mA, so its word counts only while
/// several lamps are bright. Otherwise the last answer stays.
#[derive(Debug, Clone, Copy, Default)]
pub struct LampShort(Settled);

impl LampShort {
    const LAMPS: usize = 4;
    const LAST: Duration = millis(500);

    pub const fn on(&self) -> bool {
        self.0.on()
    }

    /// `lit` is 0 while the lamps are off or dim: then the switch goes off 200 times a second by itself.
    pub fn update(&mut self, pins: BoardPins, lit: usize, now: Instant) {
        let short = !pins.contains(BoardPins::LAMPS_FINE);
        let reading = if lit < Self::LAMPS { self.on() } else { short };
        self.0.update(reading, now, Self::LAST);
    }
}

/// The 5 V converter no longer holds its voltage while the Pico still runs. Its word counts only with enough voltage at the
/// socket: from a 5 V charger it cannot make 5 V. A short dip is kept long enough to be seen and heard.
#[derive(Debug, Clone, Copy, Default)]
pub struct WeakFive {
    /// The last reading was weak too. One alone can be a disturbance.
    again: bool,
    seen: Option<Instant>,
}

impl WeakFive {
    const ENOUGH: Millivolts = Millivolts(8000);
    const KEEP: Duration = seconds(10);

    pub const fn on(&self) -> bool {
        self.seen.is_some()
    }

    pub fn update(&mut self, pins: BoardPins, vbus: Millivolts, now: Instant) {
        let weak = vbus >= Self::ENOUGH && !pins.contains(BoardPins::FIVE_VOLTS);
        if weak && self.again {
            self.seen = Some(now);
        }
        self.again = weak;
        self.seen = self.seen.filter(|seen| since(now, *seen) < Self::KEEP);
    }
}

/// A reading that has to last before it counts.
#[derive(Debug, Clone, Copy, Default)]
struct Settled {
    on: bool,
    /// Since when the reading differs from `on`.
    differs: Option<Instant>,
}

impl Settled {
    const fn on(&self) -> bool {
        self.on
    }

    fn update(&mut self, reading: bool, now: Instant, wait: Duration) {
        if reading == self.on {
            self.differs = None;
        } else if since(now, *self.differs.get_or_insert(now)) >= wait {
            self.on = reading;
            self.differs = None;
        }
    }
}

/// Whether the charger may feed lamps and motors.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChargerWatch(Settled);

impl ChargerWatch {
    /// Plugging in, and Power Delivery messages on the same wire.
    const SETTLE: Duration = millis(200);
    /// A charger that lowers its offer must be obeyed within 60 ms.
    const DROP: Duration = millis(20);

    pub const fn on(&self) -> bool {
        self.0.on()
    }

    pub fn update(&mut self, enough: bool, now: Instant) {
        let wait = if self.on() { Self::DROP } else { Self::SETTLE };
        self.0.update(enough, now, wait);
    }

    /// At once, for a voltage that is too high.
    pub fn cut(&mut self) {
        self.0 = Settled::default();
    }
}

/// Which registers of the supply a pass of the loop reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortRead {
    Nothing,
    Status,
    Policy,
    Request,
    Profiles,
    Second,
    Board,
}

/// One group at a time so that no pass gets long. What the port offers comes twice in a round.
pub const PORT_ROUND: [PortRead; 10] = [
    PortRead::Status,
    PortRead::Board,
    PortRead::Policy,
    PortRead::Nothing,
    PortRead::Request,
    PortRead::Status,
    PortRead::Profiles,
    PortRead::Nothing,
    PortRead::Second,
    PortRead::Request,
];

/// A charger with 20 V and 1.5 A, as every one of 30 W or more has: lamps, screen and Pico take 0.71 A at most, a motor
/// 0.25 A while it holds its full force. With anything less lamps and motors stay off. The chip and the measured voltage
/// have to agree.
const NEEDED: Milliamps = Milliamps(1500);

/// Two motors with 1.5 A, a third one with 2.25 A (docs/5-electronics.mdx), a fourth one with 3 A by the same count.
pub const fn motors_for(current: Milliamps) -> usize {
    match current.0 {
        3000.. => 4,
        2250.. => 3,
        1500.. => 2,
        _ => 0,
    }
}

/// What fuse F1 of the main board carries: 2.22 A in air of 50 degrees (Bel 0ZCF, page 3).
const FUSE: Milliamps = Milliamps(2200);

/// For each of `motors` motors, so that the desk stays within the current of its charger when the voltage is low: 11.5 W
/// for lamps, screen and Pico behind converters of 85 %, 0.04 A for each lever board. Two modules on a side also have to
/// stay below the 0.83 A that the fuse of their ribbon holds at 50 degrees. The same count is in
/// crates/tools/src/boards/power.rs.
pub fn motor_power(current: Milliamps, vbus: Millivolts, motors: usize) -> Watts {
    if motors == 0 {
        return Watts::default();
    }
    let volt = vbus.volts();
    let desk = 11.5 / 0.85;
    let board = 0.04 * volt;
    let each = (current.min(FUSE).amps() * volt - desk) / motors as f32 - board;
    Watts(each.min(0.355 * volt).max(0.0))
}

/// Sectors 3 and 4 of the STUSB4500 memory: the factory values, but two profiles instead of three, the second with 20 V and
/// 1.5 A, and a request for all the current the charger offers.
pub const PD_MEMORY: [[u8; 8]; 2] = [
    [0x00, 0x19, 0x54, 0xAF, 0xF5, 0x35, 0x5F, 0x00],
    [0x00, 0x64, 0x90, 0x21, 0x43, 0x00, 0x50, 0xFB],
];

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(ms: u64) -> Instant {
        Instant::from_ticks(ms * 1000)
    }

    #[test]
    fn a_charger_counts_after_a_moment_and_is_obeyed_at_once() {
        let mut watch = ChargerWatch::default();
        let mut on_at = |enough, ms| {
            watch.update(enough, at(ms));
            watch.on()
        };
        assert_eq!(
            [on_at(true, 0), on_at(true, 199), on_at(true, 200)],
            [false, false, true]
        );
        // One failed reading is no weaker charger, but after 20 ms it is.
        assert_eq!(
            [on_at(false, 210), on_at(true, 220), on_at(false, 230)],
            [true; 3]
        );
        assert_eq!([on_at(false, 249), on_at(false, 250)], [true, false]);
        watch.update(true, at(300));
        watch.update(true, at(500));
        assert!(watch.on());
        watch.cut();
        assert!(!watch.on());
    }

    #[test]
    fn a_short_counts_only_while_several_lamps_are_bright() {
        let (short, fine) = (BoardPins::empty(), BoardPins::LAMPS_FINE);
        let mut lamps = LampShort::default();
        (0..1000).for_each(|ms| lamps.update(short, 3, at(ms)));
        assert!(
            !lamps.on(),
            "the switch says the same when it feeds hardly anything"
        );
        lamps.update(short, 4, at(1000));
        lamps.update(short, 4, at(1500));
        assert!(lamps.on());
        (1500..3000).for_each(|ms| lamps.update(fine, 0, at(ms)));
        assert!(lamps.on(), "dark lamps say nothing");
        lamps.update(fine, 4, at(3000));
        lamps.update(fine, 4, at(3500));
        assert!(!lamps.on());
    }

    #[test]
    fn a_dip_of_the_five_volts_is_kept_for_a_while() {
        let weak = BoardPins::empty();
        let twenty = Millivolts(20_000);
        let mut five = WeakFive::default();
        five.update(weak, twenty, at(0));
        five.update(BoardPins::FIVE_VOLTS, twenty, at(1));
        five.update(weak, twenty, at(2));
        assert!(!five.on(), "one reading alone can be a disturbance");
        five.update(weak, twenty, at(3));
        five.update(BoardPins::FIVE_VOLTS, twenty, at(10_002));
        assert!(five.on());
        five.update(BoardPins::FIVE_VOLTS, twenty, at(10_003));
        assert!(!five.on());
        (20_000..20_100).for_each(|ms| five.update(weak, Millivolts(5000), at(ms)));
        assert!(!five.on(), "a 5 V charger cannot feed it");
    }
}
