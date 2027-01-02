//! From the raw value of a lever to the position the game gets.

use crate::feels::Feel;
use crate::low16;
use crate::module::ModuleId;
use crate::time::{Duration, millis};
use crate::units::{Percent, Permille};

/// Teeth of the belt wheels of a lever module. Everything about force, speed and angle follows from these two.
pub const ROTOR_TEETH: i32 = 64;
pub const MOTOR_TEETH: i32 = 16;
/// Steps of the encoder in the motor.
pub const ENCODER_STEPS: i32 = 4000;
/// Raw steps in one turn of the lever.
pub const MODULE_TURN: i32 = ENCODER_STEPS * ROTOR_TEETH / MOTOR_TEETH;

/// Position of a lever or a knob for the game, 14 bits: 0 is full brake, the middle is neutral.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position(u16);

impl Position {
    pub const MIN: Self = Self(0);
    pub const NEUTRAL: Self = Self(8192);
    pub const MAX: Self = Self(16383);

    pub const fn get(self) -> u16 {
        self.0
    }

    /// The nearest one there is.
    pub fn nearest(value: i32) -> Self {
        Self(low16(value.clamp(0, Self::MAX.0.into())))
    }

    fn whole(self) -> i32 {
        self.0.into()
    }

    /// Between two positions, `part` of `all` steps from the first.
    fn between(from: Self, to: Self, part: i32, all: i32) -> Self {
        Self::nearest(from.whole() + part * (to.whole() - from.whole()) / all)
    }
}

/// Raw value of a sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Raw(pub u16);

impl Raw {
    const fn whole(self) -> i32 {
        self.0 as i32
    }
}

/// Where the angle of a lever comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    PotGp26,
    PotGp27,
    PotGp28,
    /// An AS5600 on the button panel.
    Angle,
    /// The encoder of a lever module counts through its whole travel and never starts again at 0.
    Module(ModuleId),
}

impl Source {
    const FIRST_MODULE: u8 = 6;

    /// Stored in the settings and used by the configurator, so a number never changes its meaning. 0 is a lever that is
    /// not there.
    pub const fn number(self) -> u8 {
        match self {
            Self::PotGp26 => 1,
            Self::PotGp27 => 2,
            Self::PotGp28 => 3,
            Self::Angle => 4,
            Self::Module(module) => Self::FIRST_MODULE + module.number(),
        }
    }

    pub fn from_number(number: u8) -> Option<Self> {
        match number {
            1 => Some(Self::PotGp26),
            2 => Some(Self::PotGp27),
            3 => Some(Self::PotGp28),
            4 => Some(Self::Angle),
            _ => {
                let module = number.checked_sub(Self::FIRST_MODULE)?;
                ModuleId::from_number(module).map(Self::Module)
            }
        }
    }

    pub const fn module(self) -> Option<ModuleId> {
        match self {
            Self::Module(module) => Some(module),
            Self::PotGp26 | Self::PotGp27 | Self::PotGp28 | Self::Angle => None,
        }
    }

    pub const fn is_module(self) -> bool {
        matches!(self, Self::Module(_))
    }

    pub const fn is_pot(self) -> bool {
        matches!(self, Self::PotGp26 | Self::PotGp27 | Self::PotGp28)
    }

    /// Steps of its whole range. Potentiometers are oversampled to 14 bits, the AS5600 has 12 bits per turn.
    pub const fn range(self) -> i32 {
        match self {
            Self::Angle => 4096,
            Self::Module(_) => MODULE_TURN,
            Self::PotGp26 | Self::PotGp27 | Self::PotGp28 => 16384,
        }
    }

    /// Signed way from one value to another, in parts of `one` for each raw step. An angle takes the short way round,
    /// because the magnet is glued at a random angle and the travel may cross 4095/0.
    const fn way(self, from: i32, to: i32, one: i32) -> i32 {
        let way = to - from;
        let turn = self.range() * one;
        if !matches!(self, Self::Angle) {
            way
        } else if way > turn / 2 {
            way - turn
        } else if way < -turn / 2 {
            way + turn
        } else {
            way
        }
    }

    pub const fn steps(self, from: Raw, to: Raw) -> i32 {
        self.way(from.whole(), to.whole(), 1)
    }

    /// The value `steps` away.
    const fn moved(self, from: Raw, steps: i32) -> Raw {
        let value = from.whole() + steps;
        Raw(low16(match self {
            Self::Angle => value & (self.range() - 1),
            Self::PotGp26 | Self::PotGp27 | Self::PotGp28 | Self::Module(_) => value,
        }))
    }
}

/// What a lever does for the driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Drive,
    Brake,
    /// It sets the speed, from OFF at its stop.
    Cruise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeverKind {
    /// With a neutral position between brake and throttle.
    #[default]
    Drive,
    /// Train brake or another lever with two ends and no neutral position.
    Brake,
}

/// Neutral zone on each side.
pub type Zone = Permille<150>;
/// Travel past full service, with the emergency brake at its end.
pub type Emergency = Permille<250>;

/// Percent of the travel past full service that presses the emergency brake. The rest is room for the full service
/// detent, so full service alone never does.
const EMERGENCY_SHARE: i32 = 60;

/// How strong the motor of a lever works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Haptics {
    /// Without one the lever has no force.
    pub feel: Option<Feel>,
    /// Strength of the curve, at least `MIN_STRENGTH`.
    pub strength: Percent,
    /// Share of the damper compensation withheld.
    pub damping: Percent,
}

impl Haptics {
    pub const MIN_STRENGTH: u8 = 25;
}

impl Default for Haptics {
    fn default() -> Self {
        Self {
            feel: None,
            strength: Percent::FULL,
            damping: Percent::ZERO,
        }
    }
}

/// The two ends of a lever: full brake and full throttle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ends {
    pub low: Raw,
    pub high: Raw,
}

impl Ends {
    pub const fn middle(self) -> Raw {
        Raw(self.low.0.midpoint(self.high.0))
    }

    fn steps(self) -> i32 {
        self.low.0.abs_diff(self.high.0).into()
    }

    /// The travel between the hard stops of a module is 88.6 degrees. A stored range far from it gives the feel no middle
    /// to start from. From 90 on two zero marks could lie in the travel, and the angle could be a turn of the motor off.
    pub fn good_travel(self) -> bool {
        let steps = self.steps();
        steps > 82 * MODULE_TURN / 360 && steps < 90 * MODULE_TURN / 360
    }
}

/// A point the user stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalPoint {
    /// Full brake end.
    Low,
    Neutral,
    /// Full throttle end.
    High,
}

/// How a lever turns its travel into positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    /// Brake to one side of neutral, throttle to the other. Steps from the low end.
    Drive {
        neutral: i32,
    },
    /// Zero just above the low stop: the whole travel drives, and nothing brakes.
    DriveFromStop {
        neutral: i32,
    },
    /// S4 has a single OFF detent at the low stop and no central notch.
    CruiseFromStop,
    Brake,
}

/// The travel of a calibrated lever in steps from its low end.
#[derive(Debug, Clone, Copy)]
struct Travel {
    span: i32,
    /// Full service is reached here, just before the emergency zone.
    from: i32,
    to: i32,
    emergency: i32,
    used: Use,
}

/// A lever of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeverConfig {
    pub source: Source,
    pub kind: LeverKind,
    pub low: Option<Raw>,
    pub neutral: Option<Raw>,
    pub high: Option<Raw>,
    pub zone: Zone,
    pub emergency: Emergency,
    pub haptics: Haptics,
}

/// As wide as the detent.
const USUAL_ZONE: Zone = match Zone::new(15) {
    Some(zone) => zone,
    None => Zone::ZERO,
};

impl LeverConfig {
    /// A potentiometer works without calibration, a magnet does not. The motor of a module gets the lever of the Impuls,
    /// until the user chooses.
    pub fn new(source: Source, kind: LeverKind) -> Self {
        let ends = source.is_pot().then_some(Ends {
            low: Raw(0),
            high: Raw(16383),
        });
        let mut lever = Self {
            source,
            kind,
            low: ends.map(|ends| ends.low),
            neutral: None,
            high: ends.map(|ends| ends.high),
            zone: USUAL_ZONE,
            emergency: Emergency::ZERO,
            haptics: Haptics::default(),
        };
        if source.is_module() {
            lever.change_feel(Some(Feel::usual(kind)));
        }
        lever
    }

    /// Another sensor or kind of lever: the points mean something else, so it must be calibrated again. The neutral zone
    /// stays. The emergency zone stays too, unless the feel of a module brings its own.
    #[must_use]
    pub fn replaced(&self, source: Source, kind: LeverKind) -> Self {
        let new = Self::new(source, kind);
        Self {
            zone: self.zone,
            emergency: if source.is_module() {
                new.emergency
            } else {
                self.emergency
            },
            ..new
        }
    }

    pub fn ends(&self) -> Option<Ends> {
        self.low
            .zip(self.high)
            .map(|(low, high)| Ends { low, high })
    }

    /// From 90 degrees on two zero marks of the encoder could lie in the travel, so the angle could be a turn of the motor
    /// off: such ends count for nothing, and the lever gives no position.
    pub fn range(&self) -> Option<Ends> {
        let lost = |ends: &Ends| self.source.is_module() && ends.steps() >= MODULE_TURN / 4;
        self.ends().filter(|ends| !lost(ends))
    }

    /// Its force table says where neutral lies between the stops. Other feels need the point stored. The encoder index
    /// alone never defines neutral.
    pub fn finds_neutral(&self) -> bool {
        self.zero_angle().is_some()
    }

    fn zero_angle(&self) -> Option<i16> {
        let feel = self.haptics.feel.filter(|_| self.source.is_module());
        feel.filter(|_| self.kind == LeverKind::Drive)?.table().zero
    }

    /// Neutral from the two stops, with the angle of the force table.
    pub fn found_neutral(&self) -> Option<Raw> {
        let ends = self.ends().filter(|ends| ends.good_travel())?;
        let steps = i32::from(self.zero_angle()?) * MODULE_TURN / 36000;
        let away = self.source.steps(ends.low, ends.high).signum();
        let neutral = Some(self.source.moved(ends.middle(), steps * away));
        // In a short travel it can lie too close to the stop.
        neutral.filter(|_| Self { neutral, ..*self }.calibrated())
    }

    fn drives_from_stop(&self) -> bool {
        self.zero_angle().is_some_and(|zero| zero < 0)
    }

    pub fn role(&self) -> Role {
        match self.kind {
            _ if self.cruise_from_stop() => Role::Cruise,
            LeverKind::Drive => Role::Drive,
            LeverKind::Brake => Role::Brake,
        }
    }

    pub fn cruise_from_stop(&self) -> bool {
        self.drives_with(&[Feel::S4])
    }

    fn drives_with(&self, feels: &[Feel]) -> bool {
        let feel = self.haptics.feel.filter(|_| self.source.is_module());
        self.kind == LeverKind::Drive && feel.is_some_and(|feel| feels.contains(&feel))
    }

    pub fn needs_neutral_point(&self) -> bool {
        self.kind == LeverKind::Drive && !self.finds_neutral() && !self.cruise_from_stop()
    }

    /// The table of a brake is the mirror of one for driving.
    pub fn fits(&self, feel: Option<Feel>) -> bool {
        feel.is_none_or(|feel| feel.table().kind == self.kind)
    }

    /// Another feel brings its own emergency brake zone: the end of most levers is a normal position. The old detent no
    /// longer stands for zero either. Strength and damping alone change neither.
    pub fn change_feel(&mut self, feel: Option<Feel>) {
        if feel == self.haptics.feel {
            return;
        }
        self.haptics.feel = feel;
        if let Some(feel) = feel {
            self.emergency = feel.table().emergency;
        }
        if self.source.is_module() && self.kind == LeverKind::Drive {
            self.neutral = None;
            self.find_neutral();
        }
    }

    /// Uses the same centre and travel limits as the motor. False when the neutral of this lever cannot be calculated.
    pub fn find_neutral(&mut self) -> bool {
        let found = self.found_neutral();
        self.neutral = found.or(self.neutral);
        found.is_some()
    }

    pub const fn set(&mut self, point: CalPoint, raw: Raw) {
        match point {
            CalPoint::Low => self.low = Some(raw),
            CalPoint::Neutral => self.neutral = Some(raw),
            CalPoint::High => self.high = Some(raw),
        }
    }

    /// Steps from the low end, positive towards the high one.
    fn steps_up(&self, ends: Ends, raw: Raw) -> i32 {
        let way = self.source.steps(ends.low, raw);
        way * self.source.steps(ends.low, ends.high).signum()
    }

    /// No travel for a lever that may not reach the game. The motor needs both stops to make the detent, and a driving
    /// module needs a usable neutral too.
    fn travel(&self) -> Option<Travel> {
        let ends = self.range()?;
        let span = self.steps_up(ends, ends.high);
        if span < self.source.range() / 50 {
            return None;
        }
        // Leave 1% at both ends so noise cannot keep a lever off its stop.
        let margin = span / 100;
        let to = span - margin;
        let neutral = self.neutral.map(|neutral| self.steps_up(ends, neutral));
        // Only a drive lever with a neutral point has the zone.
        let from_stop = self.drives_from_stop();
        let emergency = neutral.map_or(0, |_| self.emergency.of(span));
        let emergency = if from_stop { 0 } else { emergency };
        let usable = neutral.filter(|at| at - 1 > margin + emergency && at + 1 < to);
        let (used, emergency) = if self.kind == LeverKind::Brake {
            (Use::Brake, 0)
        } else if self.cruise_from_stop() {
            (Use::CruiseFromStop, 0)
        } else if let Some(neutral) = usable {
            let used = if from_stop {
                Use::DriveFromStop { neutral }
            } else {
                Use::Drive { neutral }
            };
            (used, emergency)
        } else if self.source.is_module() || neutral.is_some() {
            // A neutral point outside of the travel: which way brakes is anybody's guess.
            return None;
        } else {
            // A potentiometer without a neutral point: its whole travel counts.
            (Use::Brake, 0)
        };
        Some(Travel {
            span,
            from: margin + emergency,
            to,
            emergency,
            used,
        })
    }

    pub fn calibrated(&self) -> bool {
        self.travel().is_some()
    }

    /// What a calibrated drive lever gives without power. One without a neutral point drives from end to end.
    pub fn zero(&self) -> Option<Position> {
        let drives = self.kind == LeverKind::Drive && self.calibrated();
        drives.then(|| self.neutral.map_or(Position::MIN, |_| self.rest()))
    }

    /// Nothing without a usable calibration.
    pub fn position(&self, raw: Raw) -> Option<Position> {
        let travel = self.travel()?;
        let at = self.steps_up(self.range()?, raw);
        Some(travel.position(at, self.zone))
    }

    /// Whether the lever is pushed well past full service. `was` is the last answer: leaving the zone takes half a percent
    /// more than entering it.
    pub fn at_emergency(&self, raw: Raw, was: bool) -> bool {
        let Some((travel, ends)) = self.travel().zip(self.range()) else {
            return false;
        };
        let end = travel.emergency * EMERGENCY_SHARE / 100;
        let more = if was { travel.span / 200 } else { 0 };
        end > 0 && self.steps_up(ends, raw) < end + more
    }
}

impl Travel {
    fn position(&self, at: i32, zone: Zone) -> Position {
        if at <= self.from {
            return match self.used {
                Use::DriveFromStop { .. } => Position::NEUTRAL,
                Use::Drive { .. } | Use::CruiseFromStop | Use::Brake => Position::MIN,
            };
        }
        if at >= self.to {
            return Position::MAX;
        }
        let neutral = match self.used {
            Use::Brake => {
                let all = self.to - self.from;
                return Position::between(Position::MIN, Position::MAX, at - self.from, all);
            }
            // Dragon 2 offBelow maps 0..=8192 to OFF. Use the entire active stroke for 0..120.
            Use::CruiseFromStop => {
                let first = Position::nearest(Position::NEUTRAL.whole() + 1);
                return Position::between(
                    first,
                    Position::MAX,
                    at - self.from,
                    self.to - self.from,
                );
            }
            // Counted from neutral itself, or every position would read too low on the plate.
            Use::DriveFromStop { neutral } => {
                if at <= neutral + zone.of(self.span) {
                    return Position::NEUTRAL;
                }
                let all = self.to - neutral;
                return Position::between(Position::NEUTRAL, Position::MAX, at - neutral, all);
            }
            Use::Drive { neutral } => neutral,
        };
        // Wider than the way to one end: the zone shrinks, neutral stays neutral.
        let shorter = (neutral - self.from).min(self.to - neutral);
        let dead = zone.of(self.span).min(shorter - 1);
        let from_neutral = at - neutral;
        if from_neutral.abs() <= dead {
            Position::NEUTRAL
        } else if from_neutral < 0 {
            let all = neutral - dead - self.from;
            Position::between(Position::MIN, Position::NEUTRAL, at - self.from, all)
        } else {
            let all = self.to - neutral - dead;
            Position::between(Position::NEUTRAL, Position::MAX, from_neutral - dead, all)
        }
    }
}

/// What the rest of the firmware sees of a lever.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Reading {
    /// Nothing while no safe position is known.
    pub position: Option<Position>,
    pub emergency: bool,
    /// No power until the lever was at neutral again.
    pub held: bool,
}

/// Smoothing in raw units (works across the 4095/0 wrap), then hysteresis on the output. In whole numbers.
#[derive(Debug, Clone, Copy, Default)]
pub struct LeverFilter {
    /// The smoothed value in 1/ONE of a raw step, and the raw step in use. Nothing before the first sample.
    smooth: Option<Smooth>,
    now: Reading,
}

#[derive(Debug, Clone, Copy)]
struct Smooth {
    value: i32,
    step: Raw,
}

impl Smooth {
    const ONE: i32 = 1 << 16;
    /// The share of the old value kept each millisecond, about 12 ms in all.
    const KEEP: i32 = Self::ONE * 92 / 100;

    const fn new(sample: Raw) -> Self {
        Self {
            value: sample.whole() * Self::ONE,
            step: sample,
        }
    }

    /// `a` times `b`, where `ONE` means 1.
    fn share(a: i32, b: i32) -> i32 {
        i32::try_from((i64::from(a) * i64::from(b)) >> 16).unwrap_or(0)
    }

    fn update(&mut self, source: Source, sample: Raw, passed: Duration) {
        // After a tenth of a second nothing is left of the old value.
        let ticks = passed.min(millis(100)).as_ticks() / 1000;
        let keep = (0..ticks).fold(Self::ONE, |keep, _| Self::share(keep, Self::KEEP));
        let way = source.way(self.value, sample.whole() * Self::ONE, Self::ONE);
        self.value += Self::share(Self::ONE - keep, way);
        if source == Source::Angle {
            self.value &= source.range() * Self::ONE - 1;
        }
        // One step of the AS5600 is more than the hysteresis on the output, so hold the step itself.
        let away = source.way(self.step.whole() * Self::ONE, self.value, Self::ONE);
        if away.abs() > Self::ONE {
            self.step = source.moved(Raw(0), (self.value + Self::ONE / 2) >> 16);
        }
    }
}

impl LeverFilter {
    const HYSTERESIS: u16 = 16;

    pub const fn now(&self) -> Reading {
        self.now
    }

    /// The raw value in use.
    pub fn raw(&self) -> Option<Raw> {
        self.smooth.map(|smooth| smooth.step)
    }

    /// `passed` is the time since the last sample.
    pub fn update(&mut self, config: &LeverConfig, sample: Raw, passed: Duration) {
        let smooth = self.smooth.get_or_insert_with(|| Smooth::new(sample));
        smooth.update(config.source, sample, passed);
        let step = smooth.step;
        self.now = Reading {
            emergency: config.at_emergency(step, self.now.emergency),
            ..self.next(config, config.position(step))
        };
    }

    fn next(&self, config: &LeverConfig, next: Option<Position>) -> Reading {
        let old = self.now.position;
        let held = |position| Reading {
            position: Some(position),
            held: true,
            ..self.now
        };
        // The calibration ends at full throttle: no power before the lever was at neutral.
        let Some(next) = next else {
            return held(Position::NEUTRAL);
        };
        if self.now.held && next > config.rest() {
            return held(old.map_or_else(|| config.rest(), |old| old.min(config.rest())));
        }
        let exact = [Position::MIN, Position::NEUTRAL, Position::MAX].contains(&next);
        let near = |old: &Position| !exact && old.0.abs_diff(next.0) < Self::HYSTERESIS;
        Reading {
            position: old.filter(near).or(Some(next)),
            held: false,
            ..self.now
        }
    }

    /// The sensor is gone: a drive lever gives no power any more, a brake stays as it was.
    pub fn lose(&mut self, config: &LeverConfig) {
        if config.kind == LeverKind::Brake {
            return;
        }
        // The next reading counts at once, a glide would pass neutral.
        self.smooth = None;
        if config.neutral.is_none() && !config.cruise_from_stop() {
            // No safe position: CabBridge switches the power off.
            self.now.position = None;
            return;
        }
        // One that was not read since the start has none: neutral would let go of what the game still has.
        self.now.position = self.now.position.map(|old| old.min(config.rest()));
        self.now.held = true;
    }
}

impl LeverConfig {
    /// The highest position without power.
    fn rest(&self) -> Position {
        match self.kind {
            LeverKind::Brake => Position::MAX,
            LeverKind::Drive if self.cruise_from_stop() => Position::MIN,
            LeverKind::Drive => Position::NEUTRAL,
        }
    }
}

/// Calibration by moving a lever from end to end.
#[derive(Debug, Clone, Copy)]
pub struct LeverSweep {
    start: Raw,
    last: Raw,
    /// Steps from the start.
    at: i32,
    min: i32,
    max: i32,
}

impl LeverSweep {
    pub const fn begin(raw: Raw) -> Self {
        Self {
            start: raw,
            last: raw,
            at: 0,
            min: 0,
            max: 0,
        }
    }

    pub fn update(&mut self, source: Source, raw: Raw) {
        self.at += source.steps(self.last, raw);
        self.last = raw;
        self.min = self.min.min(self.at);
        self.max = self.max.max(self.at);
    }

    /// False when the lever hardly moved: the old calibration stays then.
    pub fn finish(&self, config: &mut LeverConfig) -> bool {
        let source = config.source;
        if self.max - self.min < source.range() / 20 {
            return false;
        }
        // A calibrated lever keeps its direction. Otherwise the raw angle falls towards throttle, with DIR on GND.
        let rises = config.ends().map_or(source != Source::Angle, |ends| {
            source.steps(ends.low, ends.high) > 0
        });
        let least = source.moved(self.start, self.min);
        let most = source.moved(self.start, self.max);
        let ends = if rises {
            Ends {
                low: least,
                high: most,
            }
        } else {
            Ends {
                low: most,
                high: least,
            }
        };
        config.low = Some(ends.low);
        config.high = Some(ends.high);
        let span = config.steps_up(ends, ends.high);
        config.neutral = config
            .neutral
            .filter(|raw| (1..span).contains(&config.steps_up(ends, *raw)));
        config.find_neutral();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive(low: u16, neutral: u16, high: u16) -> LeverConfig {
        LeverConfig {
            low: Some(Raw(low)),
            neutral: Some(Raw(neutral)),
            high: Some(Raw(high)),
            ..LeverConfig::new(Source::Angle, LeverKind::Drive)
        }
    }

    fn settle(filter: &mut LeverFilter, lever: &LeverConfig, raw: u16) -> Reading {
        (0..200).for_each(|_| filter.update(lever, Raw(raw), millis(1)));
        filter.now()
    }

    /// Both ways round, and across 4095/0.
    #[test]
    fn the_position_follows_the_lever_from_end_to_end() {
        for (low, neutral, high) in [(2500, 2045, 1590), (1590, 2045, 2500), (300, 3940, 3485)] {
            let lever = drive(low, neutral, high);
            let step = if lever.source.steps(Raw(low), Raw(high)) < 0 {
                -1
            } else {
                1
            };
            let travel = (0..=910).map(|i| {
                lever
                    .position(lever.source.moved(Raw(low), i * step))
                    .unwrap()
            });
            assert!(travel.is_sorted());
            let ends = [low, neutral, high].map(|raw| lever.position(Raw(raw)).unwrap());
            assert_eq!(ends, [Position::MIN, Position::NEUTRAL, Position::MAX]);
        }
    }

    #[test]
    fn a_neutral_outside_of_the_travel_needs_a_calibration() {
        for neutral in [1000, 2500, 3000] {
            let lever = drive(2500, neutral, 1590);
            assert!(!lever.calibrated() && lever.position(Raw(1590)).is_none());
        }
    }

    #[test]
    fn two_equal_ends_are_no_calibration() {
        assert!(!drive(2000, 2000, 2000).calibrated());
        assert!(!drive(2000, 2010, 2020).calibrated());
    }

    #[test]
    fn a_lost_sensor_takes_the_power_until_neutral() {
        let lever = drive(2500, 2045, 1590);
        let mut filter = LeverFilter::default();
        assert_eq!(
            settle(&mut filter, &lever, 1590).position,
            Some(Position::MAX)
        );
        filter.lose(&lever);
        assert_eq!(filter.now().position, Some(Position::NEUTRAL));
        let back = settle(&mut filter, &lever, 1590);
        assert_eq!((back.position, back.held), (Some(Position::NEUTRAL), true));
        assert!(!settle(&mut filter, &lever, 2045).held);
        assert_eq!(
            settle(&mut filter, &lever, 1590).position,
            Some(Position::MAX)
        );
    }

    #[test]
    fn a_lever_that_was_not_found_yet_has_no_position() {
        let lever = drive(2500, 2045, 1590);
        let mut filter = LeverFilter::default();
        filter.lose(&lever);
        assert_eq!(filter.now().position, None);
        // Found in power, it still has to go to neutral.
        let found = settle(&mut filter, &lever, 1590);
        assert_eq!(
            (found.position, found.held),
            (Some(Position::NEUTRAL), true)
        );
        assert!(!settle(&mut filter, &lever, 2045).held);
    }

    #[test]
    fn a_lost_sensor_leaves_a_brake_as_it_was() {
        let brake = LeverConfig {
            kind: LeverKind::Brake,
            neutral: None,
            ..drive(2500, 2045, 1590)
        };
        let mut filter = LeverFilter::default();
        let before = settle(&mut filter, &brake, 2300);
        filter.lose(&brake);
        assert_eq!(filter.now(), before);
    }

    /// No power directly after the calibration, which ends at full throttle.
    #[test]
    fn a_new_calibration_gives_no_power_before_neutral() {
        let mut lever = drive(2500, 2045, 1590);
        lever.neutral = Some(Raw(3000));
        let mut filter = LeverFilter::default();
        assert!(settle(&mut filter, &lever, 1590).held);
        lever.neutral = Some(Raw(2045));
        assert_eq!(
            settle(&mut filter, &lever, 1590).position,
            Some(Position::NEUTRAL)
        );
        settle(&mut filter, &lever, 2045);
        assert_eq!(
            settle(&mut filter, &lever, 1590).position,
            Some(Position::MAX)
        );
    }

    fn module(low: u16, neutral: u16, high: u16) -> LeverConfig {
        LeverConfig {
            source: Source::Module(ModuleId::LEFT_FIRST),
            ..drive(low, neutral, high)
        }
    }

    /// Only the levers whose neutral is in the middle, and only with the travel of a module.
    #[test]
    fn neutral_is_halfway_between_the_stops() {
        for feel in [Feel::S1, Feel::S6] {
            for [low, high] in [[5100, 9039], [9039, 5100]] {
                let mut lever = module(low, low, high);
                lever.haptics.feel = Some(feel);
                assert!(lever.find_neutral());
                assert_eq!(lever.neutral, Some(Raw(7069)));
                let ends = [low, 7069, high].map(|raw| lever.position(Raw(raw)));
                let wanted = [Position::MIN, Position::NEUTRAL, Position::MAX];
                assert_eq!(ends, wanted.map(Some));
            }
        }
        let short = |lever: LeverConfig| !{ lever }.find_neutral();
        assert!(short(module(5100, 5100, 5100)) && short(module(5100, 5100, 9100)));
        assert!(short(LeverConfig {
            high: None,
            ..module(5100, 5100, 9038)
        }));
        for feel in [None, Some(Feel::S5), Some(Feel::S7), Some(Feel::S8)] {
            let mut lever = module(5100, 6600, 9038);
            lever.haptics.feel = feel;
            assert!(lever.needs_neutral_point() && !lever.find_neutral());
            assert_eq!(lever.neutral, Some(Raw(6600)));
        }
        let mut angle = drive(5100, 6600, 9038);
        assert!(!angle.find_neutral());
    }

    /// Feels that centre the neutral take the middle of the travel. The others ask for their own neutral.
    #[test]
    fn another_feel_asks_for_its_own_neutral() {
        for [low, high] in [[6414, 10236], [10236, 6414]] {
            let mut lever = module(low, 7000, high);
            lever.haptics.feel = Some(Feel::S5);
            lever.change_feel(Some(Feel::S1));
            assert_eq!(lever.neutral, Some(Raw(8325)));
            assert_eq!(lever.emergency.get(), 145);
            assert!(lever.at_emergency(Raw(low), false));
            // The same one again leaves what the driver set.
            lever.emergency = Emergency::new(101).unwrap();
            lever.change_feel(Some(Feel::S1));
            assert_eq!(lever.emergency.get(), 101);
            for (feel, emergency) in [(Feel::S5, 0), (Feel::S7, 0), (Feel::S8, 145)] {
                let mut other = lever;
                let mut filter = LeverFilter::default();
                settle(&mut filter, &other, high);
                other.change_feel(Some(feel));
                assert_eq!((other.neutral, other.emergency.get()), (None, emergency));
                assert!(other.ends().is_some() && !other.calibrated());
                let now = settle(&mut filter, &other, high);
                assert!(now.held && !now.emergency && !other.at_emergency(Raw(low), true));
                other.neutral = Some(Raw(8300));
                other.change_feel(Some(feel));
                assert_eq!(other.position(Raw(8300)), Some(Position::NEUTRAL));
                other.change_feel(Some(Feel::S6));
                assert_eq!(other.neutral, Some(Raw(8325)));
            }
        }
    }

    /// The old vehicles: neutral comes from the stops, and no zone for the emergency brake takes any of their travel.
    #[test]
    fn a_zero_near_the_stop_needs_only_the_two_stops() {
        for feel in [Feel::S11, Feel::S12, Feel::S13, Feel::S14] {
            for [low, high, zero] in [[6031, 9969, 6134], [9969, 6031, 9866]] {
                let mut lever = module(low, 8000, high);
                lever.change_feel(Some(feel));
                assert!(!lever.needs_neutral_point());
                assert_eq!(lever.neutral, Some(Raw(zero)));
                lever.emergency = Emergency::new(145).unwrap();
                assert!(!lever.at_emergency(Raw(low), false));
                let ends = [low, zero, high].map(|raw| lever.position(Raw(raw)).unwrap());
                assert_eq!(ends, [Position::NEUTRAL, Position::NEUTRAL, Position::MAX]);
                // A lost sensor: no power before it was at zero.
                let mut filter = LeverFilter::default();
                settle(&mut filter, &lever, high);
                filter.lose(&lever);
                let now = settle(&mut filter, &lever, high);
                assert_eq!((now.position, now.held), (Some(Position::NEUTRAL), true));
                settle(&mut filter, &lever, zero);
                let now = settle(&mut filter, &lever, high);
                assert_eq!((now.position, now.held), (Some(Position::MAX), false));
            }
            // So short a travel has no room for the zero: no position instead of a wrong one.
            let mut short = module(6178, 8000, 9822);
            short.change_feel(Some(feel));
            assert!(!short.calibrated());
        }
    }

    #[test]
    fn the_cruise_lever_has_its_off_at_the_stop() {
        let mut lever = LeverConfig::new(Source::Module(ModuleId::LEFT_FIRST), LeverKind::Drive);
        lever.low = Some(Raw(6223));
        lever.high = Some(Raw(10161));
        lever.change_feel(Some(Feel::S4));
        assert_eq!((lever.neutral, lever.emergency), (None, Emergency::ZERO));
        assert_eq!(lever.position(Raw(6230)), Some(Position::MIN));
        assert!(lever.position(Raw(6300)) > Some(Position::NEUTRAL));
        let mut filter = LeverFilter::default();
        settle(&mut filter, &lever, 10161);
        filter.lose(&lever);
        assert_eq!(
            settle(&mut filter, &lever, 10161).position,
            Some(Position::MIN)
        );
    }

    /// The emergency brake is pressed well past full service only, and full service alone never does it.
    #[test]
    fn the_emergency_zone_lies_behind_full_service() {
        let mut lever = drive(2500, 2045, 1590);
        lever.emergency = Emergency::new(145).unwrap();
        assert_eq!(lever.position(Raw(2365)), Some(Position::MIN));
        assert!(!lever.at_emergency(Raw(2365), false) && lever.at_emergency(Raw(2430), false));
        assert!(!lever.at_emergency(Raw(2420), false) && lever.at_emergency(Raw(2420), true));
    }

    #[test]
    fn a_sweep_finds_the_ends_and_the_centre() {
        let mut lever = LeverConfig::new(Source::Module(ModuleId::LEFT_FIRST), LeverKind::Drive);
        let mut sweep = LeverSweep::begin(Raw(8000));
        for raw in [7000, 6223, 9000, 10161, 8500] {
            sweep.update(lever.source, Raw(raw));
        }
        assert!(sweep.finish(&mut lever));
        assert_eq!(
            lever.ends(),
            Some(Ends {
                low: Raw(6223),
                high: Raw(10161)
            })
        );
        assert_eq!(lever.position(Raw(8192)), Some(Position::NEUTRAL));
        let old = lever;
        assert!(
            !LeverSweep::begin(Raw(8000)).finish(&mut lever),
            "it did not move"
        );
        assert_eq!(lever, old);
    }
}
