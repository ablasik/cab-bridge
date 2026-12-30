//! The chips on the I2C bus: contacts, lamps and the supply.

use crate::field::Field;
use crate::hardware::{Hardware, Silent, desk};
use crate::motors::MotorWires;
use crate::supply::{BoardPins, PD_MEMORY, PORT_ROUND, PortRead, PortRegisters};
use crate::time::{Duration, Instant, millis, seconds, since};

/// AS5600, the angle sensor of the button panel.
pub mod angle {
    pub const CHIP: u8 = 0x36;
    /// The raw angle follows.
    pub const STATUS: u8 = 0x0B;
    pub const GAIN: u8 = 0x1A;
}

/// MCP23017, on the panel of either layout.
pub const CONTACTS: u8 = 0x20;
const CONTACTS_DIRECTION: u8 = 0x00;
const CONTACTS_PULL_UPS: u8 = 0x0C;
const CONTACTS_LEVELS: u8 = 0x12;

/// TCA9534A on the main board.
pub const SUPPLY_PINS: u8 = 0x38;
/// The USB-C controller, a STUSB4500.
pub const PORT: u8 = 0x28;

/// A chip that lost its power for a moment recovers.
const REPEAT: Duration = seconds(1);

fn is_due(last: Option<Instant>, now: Instant, period: Duration) -> bool {
    last.is_none_or(|last| since(now, last) >= period)
}

/// The expander of the direct button panel.
#[derive(Debug, Clone, Copy, Default)]
pub struct ButtonModule {
    online: bool,
    tried: Option<Instant>,
}

impl ButtonModule {
    pub const fn online(&self) -> bool {
        self.online
    }

    /// The closed contacts, port A in the low byte. A lost module counts as released, so no horn or door button stays
    /// pressed.
    pub fn read(&mut self, field: &mut Field<impl Hardware, impl MotorWires>, now: Instant) -> u16 {
        if is_due(self.tried, now, REPEAT) {
            self.tried = Some(now);
            // All pins are inputs after a reset: add the pull-ups.
            let answer = field.write(CONTACTS, CONTACTS_PULL_UPS, &[0xFF; 2]);
            self.online = answer.is_ok();
        }
        if !self.online {
            return 0;
        }
        let levels = field.read(CONTACTS, CONTACTS_LEVELS);
        self.online = levels.is_ok();
        levels.map_or(0, |levels| !u16::from_le_bytes(levels))
    }
}

/// The contacts of the twelve buttons of the desk.
#[derive(Debug, Clone, Copy, Default)]
pub struct ButtonPanel {
    online: bool,
    set: Option<Instant>,
    read: Option<Instant>,
    pressed: u16,
    misses: u8,
}

impl ButtonPanel {
    /// Read at least this often without a change signal, because that wire may be broken.
    const LOOK: Duration = millis(20);
    const MISSES: u8 = 5;
    /// The registers 0x00 to 0x0D of the MCP23017: all pins are inputs but GPA7 and GPB7, which may only be outputs. Every
    /// change goes to INTA, for both ports. The contacts have resistors on the board, the two open inputs get those of the
    /// chip.
    const SETUP: [u8; 14] = [
        0x7F,
        0x7F,
        0,
        0,
        0x7F,
        0x7F,
        0,
        0,
        0,
        0,
        0x40,
        0x40,
        1 << 4,
        1 << 2,
    ];

    pub const fn online(&self) -> bool {
        self.online
    }

    pub const fn pressed(&self) -> u16 {
        self.pressed
    }

    pub fn update(&mut self, field: &mut Field<impl Hardware, impl MotorWires>, now: Instant) {
        if is_due(self.set, now, REPEAT) {
            self.set = Some(now);
            match field.write(CONTACTS, CONTACTS_DIRECTION, &Self::SETUP) {
                Ok(()) => self.online = true,
                Err(Silent) if self.online => self.miss(),
                Err(Silent) => {}
            }
        }
        let quiet = field.hardware.high(desk::PANEL_CHANGED);
        if !self.online || (quiet && !is_due(self.read, now, Self::LOOK)) {
            return;
        }
        let Ok(levels) = field.read(CONTACTS, CONTACTS_LEVELS) else {
            return self.miss();
        };
        self.read = Some(now);
        self.misses = 0;
        self.pressed = !u16::from_le_bytes(levels);
    }

    /// A lost chip counts as released, a single error does not.
    const fn miss(&mut self) {
        self.misses += 1;
        if self.misses > Self::MISSES {
            self.online = false;
            self.pressed = 0;
            self.misses = 0;
        }
    }
}

/// What a TLC59108F shows: a bit for each lit output, and the brightness of the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Shown {
    lit: u8,
    idle: u8,
}

/// One of the two lamp chips. All its registers in one transfer, on every change and once a second.
#[derive(Debug, Clone, Copy)]
pub struct LampChip {
    chip: u8,
    shown: Shown,
    written: Option<Instant>,
}

/// The lamps of the button panel, left and right half.
#[derive(Debug, Clone, Copy)]
pub struct LampChips(pub [LampChip; 2]);

impl Default for LampChips {
    fn default() -> Self {
        Self([LampChip::new(0x44), LampChip::new(0x45)])
    }
}

impl LampChip {
    /// From register 0 on.
    const ALL: u8 = 0x80;
    const LIT: u8 = 0xFF;
    const GLOW: u8 = 2;
    /// Every output has its own brightness.
    const OWN_PWM: u8 = 0xAA;

    const fn new(chip: u8) -> Self {
        Self {
            chip,
            shown: Shown { lit: 0, idle: 0 },
            written: None,
        }
    }

    pub fn update(
        &mut self,
        field: &mut Field<impl Hardware, impl MotorWires>,
        lit: u8,
        glow: bool,
        now: Instant,
    ) {
        let idle = if glow { Self::GLOW } else { 0 };
        let wanted = Shown { lit, idle };
        if wanted == self.shown && !is_due(self.written, now, REPEAT) {
            return;
        }
        // MODE1 = 0 wakes the chip, and it leaves the address all of its kind have.
        let mut registers = [0; 14];
        for (output, brightness) in registers.iter_mut().skip(2).take(8).enumerate() {
            let on = lit >> output & 1 == 1;
            *brightness = if on { Self::LIT } else { idle };
        }
        let [.., first, second] = &mut registers;
        *first = Self::OWN_PWM;
        *second = Self::OWN_PWM;
        self.written = Some(now);
        if field.write(self.chip, Self::ALL, &registers).is_ok() {
            self.shown = wanted;
        }
    }
}

/// Register names from ST's github.com/usb-c/STUSB4500.
mod port {
    pub const STATUS: u8 = 0x0E;
    pub const RESET: u8 = 0x23;
    pub const POLICY: u8 = 0x29;
    pub const BUFFER: u8 = 0x53;
    pub const PROFILES: u8 = 0x70;
    pub const SECOND: u8 = 0x89;
    pub const REQUEST: u8 = 0x91;
    pub const PASSWORD: u8 = 0x95;
    pub const CONTROL_0: u8 = 0x96;
    pub const CONTROL_1: u8 = 0x97;
    /// `CONTROL_0`: memory powered and out of reset.
    pub const ON: u8 = 0xC0;
    /// `CONTROL_0`: run the command in `CONTROL_1`. The chip clears it when it is done.
    pub const GO: u8 = 0x10;
    pub const KEY: u8 = 0x47;
    /// Of the memory: the first one with our settings.
    pub const FIRST_SECTOR: u8 = 3;
    /// Commands of the memory.
    pub const READ: u8 = 0x00;
    pub const LOAD: u8 = 0x01;
    pub const CHOOSE: u8 = 0x02;
    pub const ERASE: u8 = 0x05;
    pub const PROGRAM: u8 = 0x06;
    pub const SOFT_PROGRAM: u8 = 0x07;
}

/// Whether this Pico sits on the main board of the desk. Two chips are asked, so that one broken joint does not turn the
/// desk into a button panel. Not the MCP23017: a button panel has one of its own.
pub fn find_desk(hardware: &mut impl Hardware) -> bool {
    (0..10).any(|_| {
        let mut byte = [0];
        let answers = hardware.read(SUPPLY_PINS, 0, &mut byte).is_ok()
            || hardware.read(PORT, port::STATUS, &mut byte).is_ok();
        if !answers {
            hardware.wait(millis(5));
        }
        answers
    })
}

/// The memory of the USB-C controller, which decides what the desk asks a charger for.
struct PortMemory<'a, H>(&'a mut H);

impl<H: Hardware> PortMemory<'_, H> {
    fn set(&mut self, register: u8, value: u8) -> Result<(), Silent> {
        self.0.write(PORT, register, &[value])
    }

    fn run(&mut self, command: u8, sector: u8) -> Result<(), Silent> {
        self.set(port::CONTROL_1, command)?;
        self.set(port::CONTROL_0, port::ON | port::GO | sector)?;
        let start = self.0.now();
        while since(self.0.now(), start) < seconds(1) {
            let mut state = [port::GO];
            if self.0.read(PORT, port::CONTROL_0, &mut state).is_ok() && state[0] & port::GO == 0 {
                return Ok(());
            }
            self.0.wait(millis(1));
        }
        Err(Silent)
    }

    fn open(&mut self) -> Result<(), Silent> {
        self.set(port::PASSWORD, port::KEY)?;
        self.set(port::CONTROL_0, 0)?;
        self.set(port::CONTROL_0, port::ON)
    }

    fn close(&mut self) -> Result<(), Silent> {
        self.set(port::CONTROL_0, 0x40)?;
        self.set(port::PASSWORD, 0)
    }

    fn sectors() -> impl Iterator<Item = Sector> {
        let sectors = (port::FIRST_SECTOR..).zip(&PD_MEMORY);
        sectors.map(|(number, data)| Sector { number, data })
    }

    fn compare(&mut self) -> Result<bool, Silent> {
        self.open()?;
        let mut same = true;
        for sector in Self::sectors() {
            self.run(port::READ, sector.number)?;
            let mut data = [0; 8];
            self.0.read(PORT, port::BUFFER, &mut data)?;
            same &= data == *sector.data;
        }
        Ok(same)
    }

    /// Whether it holds our settings.
    fn is_ours(&mut self) -> Result<bool, Silent> {
        let same = self.compare();
        self.close()?;
        same
    }

    /// ST's sequence: choose the sectors, soft program, erase, then load and program each one.
    fn program(&mut self) -> Result<(), Silent> {
        self.set(port::PASSWORD, port::KEY)?;
        self.set(port::BUFFER, 0)?;
        self.open()?;
        let sectors = Self::sectors().fold(0, |all, sector| all | 1_u8 << sector.number);
        self.run(sectors << 3 | port::CHOOSE, 0)?;
        self.run(port::SOFT_PROGRAM, 0)?;
        self.run(port::ERASE, 0)?;
        for sector in Self::sectors() {
            self.0.write(PORT, port::BUFFER, sector.data)?;
            self.run(port::LOAD, 0)?;
            self.run(port::PROGRAM, sector.number)?;
        }
        Ok(())
    }

    fn write(&mut self) -> Result<(), Silent> {
        let done = self.program();
        self.close()?;
        done
    }
}

/// At the start. Returns whether both chips took everything: what is wrong shows up in the diagnosis later.
pub fn prepare_supply(hardware: &mut impl Hardware) -> bool {
    // All inputs. P0 selects the microSD card, and RN1 holds it high from the supply of the card: driven from here it would
    // feed a card that has no supply, while only the USB cable of the Pico is plugged in. The others are driven from outside.
    let pins = hardware.write(SUPPLY_PINS, 0x03, &[0xFF]);
    let port = set_up_port(hardware);
    pins.and(port).is_ok()
}

/// Of the memory of the STUSB4500.
struct Sector {
    number: u8,
    data: &'static [u8; 8],
}

/// Once in the life of a main board: makes it ask for 20 V and 1.5 A, then starts its USB-C side again with the new
/// values. The charger switches off for a moment, so a desk without another supply restarts here. When it fails,
/// `PortRegisters::is_set_up` keeps lamps and motors off.
///
/// # Errors
/// The chip does not answer, or does not keep the settings.
fn set_up_port(hardware: &mut impl Hardware) -> Result<(), Silent> {
    let mut memory = PortMemory(hardware);
    let known = (0..5).find_map(|_| {
        let ours = memory.is_ours().ok();
        if ours.is_none() {
            memory.0.wait(millis(100));
        }
        ours
    });
    if known.ok_or(Silent)? {
        return Ok(());
    }
    let written = (0..2).any(|_| memory.write().is_ok() && memory.is_ours() == Ok(true));
    if !written {
        return Err(Silent);
    }
    memory.set(port::RESET, 1)?;
    memory.0.wait(millis(30));
    memory.set(port::RESET, 0)
}

/// Reads the supply chips, one group of registers in a round.
#[derive(Debug, Clone, Copy, Default)]
pub struct PortReader {
    turn: usize,
    registers: PortRegisters,
}

impl PortReader {
    pub const fn registers(&self) -> &PortRegisters {
        &self.registers
    }

    /// Returns the pins of the main board when it was their turn and they could be read. A silent controller means no
    /// current.
    pub fn update(
        &mut self,
        field: &mut Field<impl Hardware, impl MotorWires>,
    ) -> Option<Result<BoardPins, Silent>> {
        self.turn = (self.turn + 1) % PORT_ROUND.len();
        let read = PORT_ROUND.get(self.turn).copied()?;
        if read == PortRead::Board {
            let pins = field.read(SUPPLY_PINS, 0);
            return Some(pins.map(|[pins]| BoardPins::from_bits_retain(pins)));
        }
        self.registers = self.next(field, read).unwrap_or_default();
        None
    }

    fn next(
        &self,
        field: &mut Field<impl Hardware, impl MotorWires>,
        read: PortRead,
    ) -> Result<PortRegisters, Silent> {
        let mut now = self.registers;
        match read {
            PortRead::Status => now.status = field.read(PORT, port::STATUS)?,
            PortRead::Policy => [now.policy] = field.read(PORT, port::POLICY)?,
            PortRead::Request => now.request = field.read(PORT, port::REQUEST)?,
            PortRead::Profiles => [now.profiles] = field.read(PORT, port::PROFILES)?,
            PortRead::Second => now.second = field.read(PORT, port::SECOND)?,
            PortRead::Nothing | PortRead::Board => {}
        }
        Ok(now)
    }
}
