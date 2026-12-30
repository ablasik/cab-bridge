//! The RS-485 of both sides with the modules on it.

use crate::chip::{Chip, State};
use dragon_bridge_firmware::module::{ModuleId, Place, Side};
use dragon_bridge_firmware::motors::MotorWires;
use std::collections::VecDeque;

/// Microseconds of one step.
pub const STEP_US: f64 = 50.0;

#[derive(Debug, Clone, Copy)]
struct Arriving {
    at: f64,
    byte: u8,
}

#[derive(Debug, Clone, Default)]
struct Ribbon {
    chips: [Chip; 2],
    cut: bool,
    wire: VecDeque<Arriving>,
}

#[derive(Debug, Clone)]
pub struct Ribbons {
    sides: [Ribbon; 2],
    /// The reset lines.
    lines: [bool; 2],
    now: f64,
    slow_talk: usize,
}

impl Default for Ribbons {
    /// The first module of each side is there.
    fn default() -> Self {
        let mut sides = [Ribbon::default(), Ribbon::default()];
        for side in &mut sides {
            side.chips[1].second = true;
            side.chips[1].there = false;
        }
        Self {
            sides,
            lines: [false; 2],
            now: 0.0,
            slow_talk: 0,
        }
    }
}

impl Ribbons {
    pub fn chip(&mut self, id: ModuleId) -> &mut Chip {
        &mut self.sides[id.side as usize].chips[id.place as usize]
    }

    /// Microseconds.
    pub const fn now(&self) -> f64 {
        self.now
    }

    /// Frames of the bootloader that a running chip had to hear.
    pub const fn slow_talk(&self) -> usize {
        self.slow_talk
    }

    pub const fn line(&self, place: Place) -> bool {
        self.lines[place as usize]
    }

    /// After something was plugged in or out.
    pub fn line_up(&mut self) {
        for side in &mut self.sides {
            for chip in &mut side.chips {
                let on = self.lines[usize::from(chip.second)] && chip.there && !side.cut;
                chip.reset(on, self.now);
            }
        }
    }

    pub fn plug(&mut self, id: ModuleId, there: bool) {
        self.chip(id).there = there;
        self.line_up();
    }

    pub fn cut(&mut self, side: Side, cut: bool) {
        self.sides[side as usize].cut = cut;
        self.line_up();
    }

    pub fn step(&mut self) {
        for chip in self.sides.iter_mut().flat_map(|side| &mut side.chips) {
            chip.step(self.now);
        }
        self.now += STEP_US;
    }
}

impl MotorWires for Ribbons {
    fn send(&mut self, side: Side, data: &[u8], fast: bool) {
        let ribbon = &mut self.sides[side as usize];
        ribbon.wire.clear();
        if ribbon.cut {
            return;
        }
        let mut sum: Vec<u8> = vec![];
        for chip in &mut ribbon.chips {
            if !fast && chip.state == State::Running {
                self.slow_talk += 1;
            }
            let mut answer = chip.hear(data, fast, self.now);
            if chip.damage.nosy && chip.state == State::Running {
                chip.heard = self.now;
            }
            if chip.damage.mute {
                answer.clear();
            }
            if sum.is_empty() {
                sum = answer;
            } else {
                // Two at once: the bus shows the AND of both.
                for (both, byte) in sum.iter_mut().zip(answer) {
                    *both &= byte;
                }
            }
        }
        let bit = if fast { 1.0 } else { 8.68 };
        let at = self.now + (2 * data.len() * 10 + 8) as f64 * bit;
        ribbon.wire = sum.into_iter().map(|byte| Arriving { at, byte }).collect();
    }

    fn receive(&mut self, side: Side, data: &mut [u8]) -> usize {
        let wire = &mut self.sides[side as usize].wire;
        let mut got = 0;
        while got < data.len() && wire.front().is_some_and(|next| next.at <= self.now) {
            data[got] = wire.pop_front().map_or(0, |next| next.byte);
            got += 1;
        }
        got
    }

    fn run(&mut self, line: Place, on: bool) {
        self.lines[line as usize] = on;
        self.line_up();
    }
}
