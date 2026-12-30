//! The chips on the I2C bus of the desk, its pins and its supply.

use dragon_bridge_firmware::supply::PD_MEMORY;

/// An MCP23017 with BANK = 0: register A and B by turns.
#[derive(Debug, Clone)]
pub struct Expander {
    pub there: bool,
    pub registers: [u8; 22],
    pub pressed: [u8; 2],
}

const LEVELS: std::ops::RangeInclusive<u8> = 0x12..=0x13;

impl Default for Expander {
    fn default() -> Self {
        let mut registers = [0; 22];
        // All pins are inputs after power on.
        registers[0] = 0xFF;
        registers[1] = 0xFF;
        Self {
            there: true,
            registers,
            pressed: [0; 2],
        }
    }
}

impl Expander {
    fn read(&self, at: u8) -> u8 {
        if !LEVELS.contains(&at) {
            return self.registers.get(usize::from(at)).copied().unwrap_or(0);
        }
        let port = usize::from(at & 1);
        // Open inputs are pulled up.
        let (inputs, latch) = (self.registers[port], self.registers[0x14 + port]);
        !self.pressed[port] & inputs | latch & !inputs
    }
}

/// STUSB4500 on a charger with 20 V. The desk asks for 1.5 A. A new one asks for 15 V in its second profile, until the
/// firmware has written its memory and restarted the port.
#[derive(Debug, Clone)]
pub struct PortController {
    registers: [u8; 256],
    memory: [[u8; 8]; 8],
}

impl Default for PortController {
    fn default() -> Self {
        let mut port = Self {
            registers: [0; 256],
            memory: [[0; 8]; 8],
        };
        port.start();
        port
    }
}

impl PortController {
    const RESET: usize = 0x23;
    const BUFFER: usize = 0x53;
    const CONTROL: usize = 0x96;
    const GO: u8 = 0x10;

    fn start(&mut self) {
        let ours = self.memory[3..5] == PD_MEMORY;
        let [profiles, volt, ampere] = if ours { [2, 400, 150] } else { [3, 300, 300] };
        self.registers[0x0E] = 1;
        self.registers[0x11] = 3;
        self.registers[0x29] = 0x18;
        self.registers[0x70] = profiles as u8;
        for (at, value) in [(0x89, volt), (0x91, ampere)] {
            let object: u32 = value << 10;
            self.registers[at..at + 4].copy_from_slice(&object.to_le_bytes());
        }
    }

    fn write(&mut self, at: usize, value: u8) {
        let was_reset = self.registers[Self::RESET] != 0;
        self.registers[at] = value;
        if at == Self::RESET && was_reset && value == 0 {
            self.start();
        }
        if at != Self::CONTROL || value & Self::GO == 0 {
            return;
        }
        let sector = &mut self.memory[usize::from(value & 7)];
        let command = self.registers[Self::CONTROL + 1] & 7;
        let buffer = &mut self.registers[Self::BUFFER..Self::BUFFER + 8];
        match command {
            0 => buffer.copy_from_slice(sector),
            6 => sector.copy_from_slice(buffer),
            _ => {}
        }
        self.registers[at] &= !Self::GO;
    }
}

/// TLC59108F: a lamp is lit when its output has a brightness of its own and that is full.
#[derive(Debug, Clone)]
pub struct LampDriver([u8; 32]);

impl Default for LampDriver {
    fn default() -> Self {
        let mut registers = [0; 32];
        registers[0] = 0x11;
        Self(registers)
    }
}

impl LampDriver {
    fn lit(&self) -> u8 {
        let awake = self.0[0] & 0x10 == 0;
        let own = |output: usize| self.0[12 + output / 4] >> (2 * (output % 4)) & 3 == 2;
        let on = |output: &usize| awake && own(*output) && self.0[2 + output] == 0xFF;
        (0..8).filter(on).fold(0, |lit, output| lit | 1 << output)
    }
}

/// What a test can break about the supply.
#[derive(Debug, Clone, Copy, Default)]
pub struct SupplyDamage {
    pub lamps_shorted: bool,
    pub weak_five: bool,
}

/// Everything on the I2C bus.
#[derive(Debug, Clone, Default)]
pub struct Chips {
    pub panel: Expander,
    pub port: PortController,
    pub lamps: [LampDriver; 2],
    pub damage: SupplyDamage,
    /// Without a main board there are only the chips of a button panel.
    pub desk: bool,
    /// A chip holds a line of the bus low.
    pub hangs: bool,
}

/// Where a register is.
#[derive(Debug, Clone, Copy)]
pub struct Register {
    pub chip: u8,
    pub at: u8,
}

impl Chips {
    pub fn has(&self, chip: u8) -> bool {
        let there = match chip {
            0x20 => self.panel.there,
            0x28 | 0x38 | 0x44 | 0x45 => self.desk,
            _ => false,
        };
        there && !self.hangs
    }

    pub fn read(&self, Register { chip, at }: Register) -> u8 {
        let place = usize::from(at);
        match chip {
            0x20 => self.panel.read(at),
            0x28 => self.port.registers[place],
            // P1: 12 V are there. P3 low: a short of the lamps. P4: a computer is at DATA.
            0x38 if at == 0 => {
                let fine = u8::from(!self.damage.lamps_shorted) << 3;
                0x12 | fine | u8::from(!self.damage.weak_five) << 5
            }
            0x44 | 0x45 => self.lamps[usize::from(chip & 1)].0[place & 31],
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, Register { chip, at }: Register, value: u8) {
        let place = usize::from(at);
        match chip {
            0x20 => {
                if let Some(register) = self.panel.registers.get_mut(place) {
                    *register = value;
                }
            }
            0x28 => self.port.write(place, value),
            0x44 | 0x45 => self.lamps[usize::from(chip & 1)].0[place & 31] = value,
            _ => {}
        }
    }

    /// The word to the Pico about a change is taken back when the contacts are read.
    pub fn clears_word(Register { chip, at }: Register) -> bool {
        chip == 0x20 && LEVELS.contains(&at)
    }

    /// Outputs of both lamp chips, the one at 0x44 in the low byte.
    pub fn lit(&self) -> u16 {
        u16::from_le_bytes([self.lamps[0].lit(), self.lamps[1].lit()])
    }
}
