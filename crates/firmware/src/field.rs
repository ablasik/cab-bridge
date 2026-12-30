//! The wires of the desk, and what cannot wait until the end of a round.

use crate::contacts::{Encoder, Phase};
use crate::hardware::{Hardware, Pin, Silent, desk};
use crate::motors::{MotorWires, Motors};

/// Clicks since they were last asked for.
#[derive(Debug, Clone, Copy, Default)]
pub struct Knob {
    encoder: Encoder,
    clicks: i32,
}

impl Knob {
    fn update(&mut self, hardware: &impl Hardware, a: Pin, b: Pin) {
        let levels = u8::from(hardware.high(a)) << 1 | u8::from(hardware.high(b));
        self.clicks += self.encoder.update(Phase::from_levels(levels));
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Knobs {
    menu: Knob,
    light: Knob,
}

/// Clicks of both knobs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Clicks {
    pub menu: i32,
    pub light: i32,
}

pub struct Field<H, W> {
    pub hardware: H,
    pub motors: Motors<W>,
    /// The button panel has none, and no motors either.
    pub knobs: Option<Knobs>,
}

impl<H: Hardware, W: MotorWires> Field<H, W> {
    pub fn new(hardware: H, wires: W, desk: bool) -> Self {
        Self {
            hardware,
            motors: Motors::new(wires),
            knobs: desk.then(Knobs::default),
        }
    }

    /// Updates both knobs and polls the motors, whose answers and targets have to keep flowing. Called before every
    /// transfer and as often as possible between the rounds.
    pub fn meanwhile(&mut self) {
        let Some(knobs) = &mut self.knobs else {
            return;
        };
        let hardware = &self.hardware;
        knobs.menu.update(hardware, desk::MENU_A, desk::MENU_B);
        knobs.light.update(hardware, desk::LIGHT_A, desk::LIGHT_B);
        self.motors.poll(self.hardware.now());
    }

    pub fn take_clicks(&mut self) -> Clicks {
        self.knobs.as_mut().map_or_else(Clicks::default, |knobs| {
            let take = core::mem::take::<i32>;
            Clicks {
                menu: take(&mut knobs.menu.clicks),
                light: take(&mut knobs.light.clicks),
            }
        })
    }

    /// # Errors
    /// The chip did not answer.
    pub fn read<const N: usize>(&mut self, chip: u8, register: u8) -> Result<[u8; N], Silent> {
        self.meanwhile();
        let mut out = [0; N];
        self.hardware.read(chip, register, &mut out)?;
        Ok(out)
    }

    /// # Errors
    /// The chip did not answer.
    pub fn write(&mut self, chip: u8, register: u8, data: &[u8]) -> Result<(), Silent> {
        self.meanwhile();
        self.hardware.write(chip, register, data)
    }

    pub fn probe(&mut self, chip: u8) -> bool {
        self.meanwhile();
        self.hardware.probe(chip)
    }
}
