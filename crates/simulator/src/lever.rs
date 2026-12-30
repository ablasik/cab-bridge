//! A lever with its motor.

use dragon_bridge_firmware::haptic::{
    GRIP, INERTIA, KT, OHM, POLES, RAD, RATIO, UNITS_PER_DEGREE, WEIGHT,
};

/// Seconds of one step.
pub const STEP: f64 = 50e-6;
/// Degrees to each side.
pub const STOP: f64 = 44.3;
/// Nm at the motor.
pub const COGGING: f64 = 0.015;
/// Degrees of the lever between two zero marks of the encoder.
pub const MARKS: f64 = 360.0 / RATIO as f64;
pub const UNITS: f64 = UNITS_PER_DEGREE as f64;

const TO_RAD: f64 = RAD as f64;

/// Who moves the lever.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Hand {
    #[default]
    Away,
    /// Holds it at an angle, as stiff as an arm.
    Holds(f64),
    /// As strong and quick as it takes, for the virtual desk.
    Puts(f64),
}

#[derive(Debug, Clone, Copy)]
pub struct Lever {
    pub degrees: f64,
    /// rad/s
    pub speed: f64,
    pub hand: Hand,
    pub friction: f64,
    /// Where the zero mark is, again after every turn of the motor.
    pub mark: f64,
    /// A
    pub current: f64,
    /// The highest torque so far in Nm.
    pub most: f64,
}

impl Default for Lever {
    fn default() -> Self {
        Self {
            degrees: 0.0,
            speed: 0.0,
            hand: Hand::Away,
            friction: 0.6 * f64::from(GRIP),
            mark: 5.0,
            current: 0.0,
            most: 0.0,
        }
    }
}

impl Lever {
    /// One step with the current the chip wants. True when the zero mark passed.
    pub fn step(&mut self, wanted: f64) -> bool {
        let before = self.degrees;
        if let Hand::Puts(at) = self.hand {
            // Quicker, and the lever jumps when a busy computer holds up core 1: the firmware takes that for a chip that has
            // started again.
            let most = 20.0 / TO_RAD * STEP;
            self.degrees += (at - self.degrees).clamp(-most, most);
            self.speed = 0.0;
            self.current = 0.0;
            return self.passed(before);
        }
        let (ratio, inertia) = (f64::from(RATIO), f64::from(INERTIA));
        self.current += (wanted - self.current) * STEP / 0.2e-3;
        let x = self.degrees * TO_RAD;
        let torque = self.current * ratio * f64::from(KT);
        self.most = self.most.max(torque.abs());
        let magnets = (4.0 * (x * ratio * f64::from(POLES) + 0.7)).sin();
        let mut sum = torque + f64::from(WEIGHT) * x.sin() - ratio * COGGING * magnets;
        if let Hand::Holds(at) = self.hand {
            sum += 60.0 * (at - self.degrees) * TO_RAD - 0.3 * self.speed;
        }
        if self.degrees.abs() > STOP {
            let beyond = self.degrees - STOP.copysign(self.degrees);
            sum += -400.0 * beyond * TO_RAD - 0.4 * self.speed;
        }
        let drag = self.friction / inertia * STEP;
        self.speed += sum / inertia * STEP;
        self.speed = if self.speed.abs() <= drag {
            0.0
        } else {
            self.speed - drag.copysign(self.speed)
        };
        self.degrees += self.speed * STEP / TO_RAD;
        self.passed(before)
    }

    /// Which mark lies below this angle.
    fn turn(&self, degrees: f64) -> i64 {
        ((degrees - self.mark) / MARKS).floor() as i64
    }

    fn passed(&self, before: f64) -> bool {
        self.turn(before) != self.turn(self.degrees)
    }

    pub fn on_mark(&self) -> bool {
        let way = (self.degrees - self.mark).rem_euclid(MARKS);
        way.min(MARKS - way) < 0.02
    }
}

/// Power in the copper of a motor in W.
pub fn copper(current: f64) -> f64 {
    current * current * f64::from(OHM)
}
