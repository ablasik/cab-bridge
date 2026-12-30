//! From contacts that bounce to presses and clicks.

use crate::buttons::Buttons;
use crate::time::{Duration, millis};

/// Contacts that count only after they stayed the same. A lever module is asked for each contact at least every 10 ms, so
/// a second reading is always there.
#[derive(Debug, Clone, Copy)]
pub struct Debounce {
    state: Buttons,
    changed: [Duration; 64],
}

impl Default for Debounce {
    fn default() -> Self {
        Self {
            state: Buttons::empty(),
            changed: [Duration::from_ticks(0); 64],
        }
    }
}

impl Debounce {
    const HOLD: Duration = millis(20);

    /// `passed` since the last call.
    pub fn update(&mut self, reading: Buttons, passed: Duration) -> Buttons {
        for (i, changed) in self.changed.iter_mut().enumerate() {
            let button = Buttons::from_bits_retain(1 << i);
            if !(reading ^ self.state).intersects(button) {
                *changed = Duration::from_ticks(0);
                continue;
            }
            *changed += passed.min(Self::HOLD);
            if *changed >= Self::HOLD {
                self.state.toggle(button);
                *changed = Duration::from_ticks(0);
            }
        }
        self.state
    }
}

/// The two contacts of a knob, open or closed to ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Phase(u8);

impl Phase {
    /// Both open: the knob lies in a detent.
    const DETENT: Self = Self(3);

    /// Levels of the pins with A in bit 1 and B in bit 0.
    pub const fn from_levels(levels: u8) -> Self {
        Self(levels & 3)
    }
}

/// Encoder with one full cycle per detent.
#[derive(Debug, Clone, Copy)]
pub struct Encoder {
    phase: Phase,
    quarters: i32,
}

impl Default for Encoder {
    fn default() -> Self {
        Self {
            phase: Phase::DETENT,
            quarters: 0,
        }
    }
}

impl Encoder {
    /// Returns a click: -1, 0 or 1.
    pub fn update(&mut self, now: Phase) -> i32 {
        const STEP: [i32; 16] = [0, -1, 1, 0, 1, 0, 0, -1, -1, 0, 0, 1, 0, 1, -1, 0];
        let change = usize::from(self.phase.0 << 2 | now.0);
        self.quarters += STEP.get(change).copied().unwrap_or(0);
        self.phase = now;
        if now != Phase::DETENT {
            return 0;
        }
        let quarters = core::mem::take(&mut self.quarters);
        if quarters.abs() >= 2 {
            quarters.signum()
        } else {
            0
        }
    }
}
