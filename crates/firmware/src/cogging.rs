//! The magnets of the motor pull the lever from step to step, 200 times in a turn of the motor. While the lever looks for
//! its zero this learns how strong they are and where, and afterwards the motor pushes against them.
//!
//! A model of the lever runs beside the real one. Where the two drift apart, the model lacks a pull. The part of that
//! pull which is a wave with the pitch of the magnets goes into the push. With the right push the lever moves evenly,
//! so what else is wrong in the model matters less and less.

use crate::haptic::{ChipPosition, DAMPER, INERTIA, RAD, SPRING, UNITS_PER_RAD};
use crate::time::{Duration, millis};
use crate::units::{NewtonMetres, Radians};
use crate::whole;

/// Length of one magnet step in `ACTUAL_POSITION` units: four steps per pole pair.
const STEP: i32 = 65536 / 4;
/// kg m2 of the model. Lighter than calculated: a lever heavier than its model is learned well, a lighter one is not. In the
/// simulation this is right from 0.6 to 1.5 times the calculated inertia.
const MODEL: f32 = 0.65 * INERTIA;
/// How fast the model follows the lever, in rad/s.
const FOLLOW: f32 = 300.0;
/// Part of an error that one sample takes away.
const GAIN: f32 = 0.03;
/// Nm at the lever. The magnets have 0.05 to 0.08.
const MOST: f32 = 0.12;
/// Nm. What has not come to rest by then was a hand, not the magnets. The magnets are not equal all round the motor
/// either, so a little is left.
const RESTLESS: f32 = 0.03;
/// Rad of travel until the push is right.
const ENOUGH: f32 = 12.0 * RAD;
/// Without a step of the encoder for so long the lever stands, and its friction may be anything.
const STANDS_S: f32 = 4e-3;
/// rad/s at the lever: from here on the push comes too late, at twice that there is none.
const FAST: f32 = 1.5;

/// Sine of a part of a turn, 0.2 % off. The one from `libm` takes too long on every round.
fn sine(turn: f32) -> f32 {
    let turn = turn - libm::floorf(turn);
    let (half, sign) = if turn < 0.5 {
        (2.0 * turn, 1.0)
    } else {
        (2.0 * turn - 1.0, -1.0)
    };
    let hump = half * (1.0 - half);
    sign * 16.0 * hump / (5.0 - 4.0 * hump)
}

/// A pull that comes again with every step of the magnets.
#[derive(Debug, Clone, Copy, Default)]
struct Wave {
    sine: f32,
    cosine: f32,
}

impl Wave {
    /// A wave of height 1, at its phase in this place.
    fn at(place: ChipPosition) -> Self {
        let turn = place.0.rem_euclid(STEP) as f32 / STEP as f32;
        Self {
            sine: sine(turn),
            cosine: sine(turn + 0.25),
        }
    }

    fn times(self, other: Self) -> f32 {
        self.sine * other.sine + self.cosine * other.cosine
    }

    /// Moves part of the way towards another one.
    fn follow(&mut self, other: Self, part: f32) {
        self.sine += part * (other.sine - self.sine);
        self.cosine += part * (other.cosine - self.cosine);
    }

    fn height(self) -> f32 {
        libm::sqrtf(self.times(self))
    }
}

/// What a torque of 1 Nm makes of the distance between the lever and its model.
#[derive(Debug, Clone, Copy, Default)]
struct Echo {
    way: f32,
    speed: f32,
}

impl Echo {
    fn step(&mut self, torque: f32, dt: f32) {
        self.speed += (torque / MODEL - FOLLOW * FOLLOW * self.way) * dt;
        self.way += (self.speed - 1.4 * FOLLOW * self.way) * dt;
    }
}

/// The lever as it should move.
#[derive(Debug, Clone, Copy, Default)]
struct Model {
    /// Rad from the last sample to the lever of the model.
    ahead: f32,
    speed: f32,
    sine: Echo,
    cosine: Echo,
    steady: Echo,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Cogging {
    /// Nm at the lever.
    pull: Wave,
    /// The same, some way behind.
    before: Wave,
    /// Nm of friction and weight.
    steady: f32,
    model: Model,
    last: Option<ChipPosition>,
    /// Seconds since the last step of the encoder.
    still: f32,
    /// Rad.
    learned: f32,
    settled: bool,
}

impl Cogging {
    /// One sample of the search. Until now the spring in the chip pulled to `target`.
    pub fn learn(&mut self, at: ChipPosition, target: ChipPosition, passed: Duration) {
        let Some(last) = self.last.replace(at) else {
            return;
        };
        self.still = if at == last {
            self.still + passed.as_secs_f32()
        } else {
            0.0
        };
        if self.still > STANDS_S {
            self.model = Model::default();
            return;
        }
        let moved = at.angle(last).0;
        // Use the middle of the way, or the push would be learned too late.
        self.predict(last.turned(Radians(moved / 2.0)), target, passed);
        self.model.ahead -= moved;
        self.correct();
        self.learned += moved.abs();
        self.before
            .follow(self.pull, (moved.abs() / (2.0 * RAD)).min(1.0));
    }

    /// The search reverses direction, and the friction reverses with it.
    pub fn turn_round(&mut self) {
        self.steady = -self.steady;
        self.model = Model::default();
    }

    fn predict(&mut self, place: ChipPosition, target: ChipPosition, passed: Duration) {
        let dt = passed.min(millis(3)).as_secs_f32();
        let wave = Wave::at(place);
        let model = &mut self.model;
        let error = -model.ahead;
        let torque = SPRING * target.angle(place).0 - DAMPER * model.speed
            + self.pull.times(wave)
            + self.steady;
        model.speed += (torque / MODEL + FOLLOW * FOLLOW * error) * dt;
        model.ahead += (model.speed + 1.4 * FOLLOW * error) * dt;
        model.sine.step(wave.sine, dt);
        model.cosine.step(wave.cosine, dt);
        model.steady.step(1.0, dt);
    }

    fn correct(&mut self) {
        let Model {
            ahead,
            sine,
            cosine,
            steady,
            ..
        } = self.model;
        let all = sine.way * sine.way + cosine.way * cosine.way + steady.way * steady.way;
        // As long as the lever has just begun to move there is nothing to learn from.
        let least = 0.1 / (MODEL * FOLLOW * FOLLOW);
        let more = -GAIN * ahead / (all + least * least);
        self.pull.sine += more * sine.way;
        self.pull.cosine += more * cosine.way;
        self.steady += more * steady.way;
        let height = self.pull.height();
        if height > MOST {
            self.pull.sine *= MOST / height;
            self.pull.cosine *= MOST / height;
        }
    }

    /// The zero mark has passed, so places get other numbers from now on. The lever is at `at` now.
    pub fn renumber(&mut self, at: ChipPosition, target: ChipPosition, passed: Duration) {
        let Some(last) = self.last.replace(at) else {
            return;
        };
        self.predict(last, target, passed);
        let old = last.0.wrapping_add(whole(self.model.ahead * UNITS_PER_RAD));
        self.model.ahead = 0.0;
        let turned = Wave::at(ChipPosition(old.wrapping_sub(at.0)));
        for wave in [&mut self.pull, &mut self.before] {
            *wave = Wave {
                sine: wave.sine * turned.cosine - wave.cosine * turned.sine,
                cosine: wave.sine * turned.sine + wave.cosine * turned.cosine,
            };
        }
    }

    pub fn enough(&self) -> bool {
        self.learned >= ENOUGH
    }

    /// The search is over. When a hand disturbed it, what was learned is not used and the motor gives no push.
    pub fn finish(&mut self) {
        let left = Wave {
            sine: self.pull.sine - self.before.sine,
            cosine: self.pull.cosine - self.before.cosine,
        };
        self.settled = self.enough() && left.height() < RESTLESS && self.pull.height() < MOST;
    }

    /// The target of the search with the push against what is known so far.
    pub fn trial(&self, at: ChipPosition, target: ChipPosition, late: Duration) -> ChipPosition {
        let ahead = whole(self.model.speed * late.as_secs_f32() * UNITS_PER_RAD);
        let place = ChipPosition(at.0.wrapping_add(ahead));
        target.turned(Radians(-self.pull.times(Wave::at(place)) / SPRING))
    }

    /// The push against the magnets in this place, in the direction the encoder counts.
    pub fn push(&self, place: ChipPosition, speed: f32) -> NewtonMetres {
        if !self.settled {
            return NewtonMetres(0.0);
        }
        let share = (2.0 - speed.abs() / FAST).clamp(0.0, 1.0);
        NewtonMetres(-share * self.pull.times(Wave::at(place)))
    }
}
