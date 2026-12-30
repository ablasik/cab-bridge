//! The force of one lever: the line of its feel, its weight, and the limits.

use crate::curve::ForceCurve;
use crate::feels::{FEEL_POINTS, Feel};
use crate::lever::{ENCODER_STEPS, Haptics, MODULE_TURN, MOTOR_TEETH, ROTOR_TEETH, Raw};
use crate::time::{Duration, micros, millis};
use crate::units::{NewtonMetres, Radians, Watts};
use crate::{low16, whole};

// Lever and motor (StepperOnline 17HS15-1504-ME1K), docs/6-design.mdx

/// From the axle to the middle of the grip in m.
pub const GRIP: f32 = 0.105;
pub const RATIO: f32 = ROTOR_TEETH as f32 / MOTOR_TEETH as f32;
/// Nm per A of current vector: 0.45 Nm with 1.5 A in both coils.
pub const KT: f32 = 0.212;
/// Resistance of a coil, 75 degrees warmer than its data sheet says.
pub const OHM: f32 = 1.3 * 2.3;
/// kg m2 at the axle: the lever, and the motor through the belt.
pub const INERTIA: f32 = 8.6e-4 + 57e-7 * RATIO * RATIO;
/// Nm of the weight of the lever, when it lies flat.
pub const WEIGHT: f32 = 0.094;
/// Pole pairs.
pub const POLES: i32 = 50;

// Limits

/// Nm at the axle.
pub const FORCE_MAX: f32 = 8.0 * GRIP;
/// Copper and push together, or the supply breaks down.
pub const POWER_MAX: Watts = Watts(7.0);
/// W in the copper, averaged over a minute.
pub const HEAT_MAX: f32 = 2.0;
const HEAT_S: f32 = 60.0;
const RAMP_S: f32 = 0.3;
/// While the lever looks for its zero.
pub const WEAK: f32 = 2.5 * GRIP;

// The spring in the chip: it pulls with F when its target stands F / SPRING ahead

/// Nm/rad at the lever.
pub const SPRING: f32 = 15.0;
/// Nms/rad at the lever.
pub const DAMPER: f32 = 0.03;
/// Nm/rad: the steepest flank a feel may have.
const FLANK_MAX: f32 = 15.0;
const ZETA: f32 = 0.4;
const DAMPING_MIN: f32 = 0.01;
/// From a sample to the new target in the chip.
const LATE_S: f32 = 0.4e-3;

pub const RAD: f32 = 0.017_453_292;
/// Steps of `ACTUAL_POSITION`: 65536 for each pole pair, PM p. 71.
pub const UNITS_PER_DEGREE: f32 = 65536.0 * POLES as f32 * RATIO / 360.0;
pub const UNITS_PER_RAD: f32 = UNITS_PER_DEGREE / RAD;
pub const WATT_PER_NM2: f32 = OHM / (RATIO * KT * RATIO * KT);

pub const fn milliamps(nm: f32) -> i32 {
    whole(nm / (RATIO * KT) * 1000.0 + 0.5)
}

/// Where a motor stands, in steps from the zero mark of its encoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ChipPosition(pub i32);

/// Raw value of the zero mark.
const RAW_ZERO: i32 = 8192;
const _: () = assert!(
    RAW_ZERO > MODULE_TURN / 4 && RAW_ZERO + MODULE_TURN / 4 < 0x10000,
    "a travel to either side of the mark fits into the settings"
);
const UNITS_PER_RAW: f32 = 65536.0 * POLES as f32 / ENCODER_STEPS as f32;

impl ChipPosition {
    /// For the settings: steps of the encoder.
    pub const fn raw(self) -> Raw {
        let half = if self.0 < 0 { -0.5 } else { 0.5 };
        Raw(low16(
            RAW_ZERO + whole(self.0 as f32 / UNITS_PER_RAW + half),
        ))
    }

    pub const fn from_raw(raw: Raw) -> Self {
        Self(whole((raw.0 as i32 - RAW_ZERO) as f32 * UNITS_PER_RAW))
    }

    /// Angle from `middle`.
    pub const fn angle(self, middle: Self) -> Radians {
        Radians((self.0 - middle.0) as f32 / UNITS_PER_RAD)
    }

    /// The place at this angle from here.
    #[must_use]
    pub const fn turned(self, angle: Radians) -> Self {
        Self(self.0 + whole(angle.0 * UNITS_PER_RAD))
    }
}

/// `EXTERNAL_TEMPERATURE` of the sensor on the motor (10 kOhm, B 3984) behind 2k2 and 2k2: 2.5 V are 65535, PM p. 84. The
/// converter ends at 1.25 V (DS p. 54), that is 76 degrees, so everything has to happen below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Temperature(pub u16);

impl Temperature {
    /// -30 degrees.
    pub const BROKEN: Self = Self(900);
    /// 60 degrees: from here on less force.
    pub const FADE: Self = Self(27756);
    /// 70 degrees: no force.
    pub const STOP: Self = Self(31027);
    /// 72 degrees: the chip switches the motor off by itself.
    pub const CHIP: Self = Self(31609);
    /// 75 degrees, where no motor gets that was stopped at 70.
    pub const SHORTED: Self = Self(32500);

    /// The share of the force a motor this warm may give.
    pub fn share(self) -> f32 {
        if self <= Self::FADE {
            1.0
        } else {
            f32::from(Self::STOP.0.saturating_sub(self.0)) / f32::from(Self::STOP.0 - Self::FADE.0)
        }
    }

    pub fn celsius(self) -> i32 {
        let volt = f32::from(self.0) * 2.5 / 65535.0;
        let ohm = if volt > 0.001 {
            3.3 * 2200.0 / volt - 4400.0
        } else {
            1e7
        };
        let kelvin = 1.0 / (1.0 / 298.15 + libm::logf(ohm / 10000.0) / 3984.0);
        whole(libm::roundf(kelvin - 273.15))
    }
}

/// A point of the feel, and the way to the next one.
#[derive(Debug, Clone, Copy, Default)]
struct Knot {
    at: f32,
    torque: f32,
    slope: f32,
    damping: f32,
}

/// Where the lever is.
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub angle: Radians,
    /// Since the last sample.
    pub passed: Duration,
}

/// What a step may use.
#[derive(Debug, Clone, Copy)]
pub struct Supply {
    /// Lowers the force of a warm motor.
    pub share: f32,
    /// For this motor.
    pub power: Watts,
}

#[derive(Debug, Clone)]
pub struct Haptic {
    chosen: Option<Haptics>,
    knots: [Knot; FEEL_POINTS],
    count: usize,
    line: usize,
    /// Nm that give `HEAT_MAX` in the copper.
    held: f32,
    /// W, averaged.
    heat: f32,
    /// Nm of the last step.
    force: f32,
    /// Where the lever was at the last step.
    seen: Option<f32>,
    speed: f32,
    ramp: f32,
}

impl Default for Haptic {
    fn default() -> Self {
        Self {
            chosen: None,
            knots: [Knot::default(); FEEL_POINTS],
            count: 0,
            line: 0,
            held: libm::sqrtf(HEAT_MAX / WATT_PER_NM2),
            heat: 0.0,
            force: 0.0,
            seen: None,
            speed: 0.0,
            ramp: 0.0,
        }
    }
}

impl Haptic {
    pub fn matches(&self, choice: Haptics) -> bool {
        self.chosen == Some(choice)
    }

    /// False for a lever without force.
    pub fn choose(&mut self, choice: Haptics) -> bool {
        self.chosen = Some(choice);
        self.count = 0;
        self.restart();
        let Some(feel) = choice.feel.map(Feel::table) else {
            return false;
        };
        if choice.strength.get() < Haptics::MIN_STRENGTH {
            return false;
        }
        let gain = choice.strength.share();
        for (knot, point) in self.knots.iter_mut().zip(feel.points) {
            *knot = Knot {
                at: f32::from(point.deg) * (0.01 * RAD),
                torque: f32::from(point.newton) * (0.01 * GRIP) * gain,
                ..Knot::default()
            };
        }
        let mut rest = self.knots.get_mut(..feel.points.len()).unwrap_or_default();
        while let [knot, next, ..] = rest {
            let slope = (next.torque - knot.torque) / (next.at - knot.at);
            if next.at <= knot.at || -slope > FLANK_MAX {
                return false;
            }
            knot.slope = slope;
            // Only a flank that pulls back swings, so only it is damped. Free travel stays light.
            knot.damping = if slope < 0.0 {
                DAMPING_MIN.max(2.0 * ZETA * libm::sqrtf(-slope * INERTIA))
            } else {
                DAMPING_MIN
            };
            rest = rest.get_mut(1..).unwrap_or_default();
        }
        self.count = feel.points.len();
        true
    }

    pub const fn ready(&self) -> bool {
        self.count > 0
    }

    pub const fn heat(&self) -> Watts {
        Watts(self.heat)
    }

    pub const fn torque(&self) -> NewtonMetres {
        NewtonMetres(self.force)
    }

    /// The force fades in again. The motor stays as warm as it is.
    pub const fn restart(&mut self) {
        self.seen = None;
        self.ramp = 0.0;
        self.line = 0;
    }

    /// The part of the feel this angle lies on.
    fn find(&mut self, angle: f32) -> Knot {
        let at = |i: usize| self.knots.get(i).map_or(0.0, |knot| knot.at);
        while self.line + 2 < self.count && angle > at(self.line + 1) {
            self.line += 1;
        }
        while self.line > 0 && angle < at(self.line) {
            self.line -= 1;
        }
        self.knots.get(self.line).copied().unwrap_or_default()
    }

    /// Nm of the feel. Beyond its ends the force stays.
    fn table(&self, angle: f32, knot: &Knot) -> f32 {
        let ends = self.knots.get(..self.count).unwrap_or_default();
        match (ends.first(), ends.last()) {
            (Some(first), _) if angle <= first.at => first.torque,
            (_, Some(last)) if angle >= last.at => last.torque,
            _ => knot.torque + knot.slope * (angle - knot.at),
        }
    }

    /// From the angle now to the place of the target of the spring in the chip. `magnets` gives the push
    /// against the magnets of the motor at an angle and a speed.
    pub fn step(
        &mut self,
        sample: Sample,
        supply: Supply,
        curve: Option<&ForceCurve>,
        magnets: impl Fn(Radians, f32) -> NewtonMetres,
    ) -> Radians {
        let Sample { angle, passed } = sample;
        let x = angle.0;
        // Never 0: the speed is divided by it.
        let dt = passed.max(micros(200)).as_secs_f32();
        // After a pause the old speed says nothing.
        let seen = self
            .seen
            .filter(|_| passed <= millis(10))
            .unwrap_or_else(|| {
                self.speed = 0.0;
                self.ramp = 0.0;
                x
            });
        let blend = 300.0 * dt;
        self.speed += blend / (1.0 + blend) * ((x - seen) / dt - self.speed);
        self.seen = Some(x);
        let ahead = x + self.speed * (LATE_S + dt / 2.0);
        let knot = self.find(ahead);

        // Only a validated, locally interpolated table can replace the static grip force. Gravity, start ramp, heat and
        // supply limits below still apply.
        let wanted = curve.map_or_else(
            || self.table(ahead, &knot),
            |curve| curve.torque(Radians(ahead), self.speed).0,
        );
        self.ramp = (self.ramp + dt / RAMP_S).min(1.0);
        // sin(x) = x, 10 % off at 44 degrees
        let against = magnets(Radians(ahead), self.speed).0;
        self.force = self.limit((wanted - WEIGHT * ahead + against) * self.ramp, dt, supply);
        // The spring lags behind a moving lever, and its damper brakes more than most feels want: both taken off again.
        let compensation = curve.map_or_else(
            || {
                let drag = self.chosen.map_or(0.0, |c| c.damping.share());
                (DAMPER - knot.damping).max(0.0) * (1.0 - drag)
            },
            |curve| DAMPER * 0.25 * (1.0 - curve.settings().damping.share()),
        );
        Radians(ahead + (self.force + compensation * self.speed) / SPRING)
    }

    fn limit(&mut self, wanted: f32, dt: f32, supply: Supply) -> f32 {
        // What the motor may hold for ever takes over from what it may give for some seconds.
        let warm = (4.0 * (self.heat / HEAT_MAX - 0.75)).clamp(0.0, 1.0);
        let most = (FORCE_MAX - warm * (FORCE_MAX - self.held)) * supply.share;
        let force = wanted.max(-most).min(most);
        let copper = force * force * WATT_PER_NM2;
        let watt = copper + (force * self.speed).max(0.0);
        self.heat += (copper - self.heat) * dt / HEAT_S;
        let allowed = supply.power.0.min(POWER_MAX.0);
        if watt > allowed {
            force * (allowed / watt)
        } else {
            force
        }
    }
}
