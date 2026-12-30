//! The two knobs of the desk.

use crate::lever::Position;
use crate::protocol;
use crate::shared::KnobAction;
use crate::state::KnobState;
use crate::time::{Duration, Instant, millis, since};

/// From clicks and pushes to what the driver means.
#[derive(Debug, Clone, Copy, Default)]
pub struct MenuKnob {
    turn: u8,
    pushed: Option<Instant>,
    /// This push has done its work.
    used: bool,
}

/// 24 clicks per revolution.
fn turned(turn: u8, clicks: i32) -> u8 {
    u8::try_from((i32::from(turn) + clicks).rem_euclid(24)).unwrap_or(0)
}

impl MenuKnob {
    const LONG: Duration = millis(700);

    /// At most a turn and a push in one round.
    pub fn update(&mut self, clicks: i32, pushed: bool, now: Instant) -> [Option<KnobAction>; 2] {
        self.turn = turned(self.turn, clicks);
        let turn = (clicks != 0).then_some(if pushed {
            KnobAction::PushedAndTurned(clicks)
        } else {
            KnobAction::Turned(clicks)
        });
        if !pushed {
            let short = self.pushed.take().is_some() && !self.used;
            self.used = false;
            return [turn, short.then_some(KnobAction::Pressed)];
        }
        let began = *self.pushed.get_or_insert(now);
        self.used |= clicks != 0;
        let long = !self.used && since(now, began) >= Self::LONG;
        self.used |= long;
        [turn, long.then_some(KnobAction::Held)]
    }
}

/// One click is one setting, a push switches the lights off.
#[derive(Debug, Clone, Copy, Default)]
pub struct LightKnob {
    turn: u8,
    setting: u8,
    /// Somebody used it: a restart must not switch the lights off.
    known: bool,
    pushed: bool,
}

impl LightKnob {
    pub fn update(&mut self, clicks: i32, pushed: bool, settings: u8) {
        self.turn = turned(self.turn, clicks);
        self.known |= clicks != 0 || pushed;
        self.pushed = pushed;
        let last = i32::from(settings) - 1;
        let setting = (i32::from(self.setting) + clicks).clamp(0, last.max(0));
        self.setting = if pushed {
            0
        } else {
            u8::try_from(setting).unwrap_or(0)
        };
    }
}

impl MenuKnob {
    pub const fn state(&self) -> KnobState {
        KnobState {
            turn: self.turn,
            pushed: self.pushed.is_some(),
        }
    }
}

impl LightKnob {
    pub const fn state(&self) -> KnobState {
        KnobState {
            turn: self.turn,
            pushed: self.pushed,
        }
    }

    pub const fn setting(&self) -> u8 {
        self.setting
    }

    /// For the game, once somebody used the knob.
    pub fn position(&self, settings: u8) -> Option<Position> {
        let position = protocol::knob_position(self.setting, settings);
        self.known.then_some(position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(ms: u64) -> Instant {
        Instant::from_ticks(ms * 1000)
    }

    #[test]
    fn a_push_is_short_or_long_or_a_turn() {
        let mut knob = MenuKnob::default();
        assert_eq!(knob.update(0, true, at(0)), [None, None]);
        assert_eq!(knob.update(0, true, at(699)), [None, None]);
        assert_eq!(
            knob.update(0, false, at(699)),
            [None, Some(KnobAction::Pressed)]
        );
        knob.update(0, true, at(1000));
        assert_eq!(
            knob.update(0, true, at(1700)),
            [None, Some(KnobAction::Held)]
        );
        assert_eq!(knob.update(0, true, at(9000)), [None, None], "only once");
        assert_eq!(knob.update(0, false, at(9001)), [None, None]);
        let turned = Some(KnobAction::PushedAndTurned(2));
        assert_eq!(knob.update(2, true, at(9100)), [turned, None]);
        assert_eq!(knob.update(0, true, at(9900)), [None, None]);
        assert_eq!(knob.update(0, false, at(9901)), [None, None]);
        let turned = Some(KnobAction::Turned(-1));
        assert_eq!(knob.update(-1, false, at(9902)), [turned, None]);
    }

    #[test]
    fn a_restart_does_not_switch_the_lights_off() {
        let mut knob = LightKnob::default();
        knob.update(0, false, 8);
        assert_eq!(knob.position(8), None);
        knob.update(9, false, 8);
        assert_eq!((knob.setting(), knob.position(8)), (7, Some(Position::MAX)));
        knob.update(0, true, 8);
        assert_eq!(knob.position(8), Some(Position::MIN));
    }
}
