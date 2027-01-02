//! What the two cores tell each other. Core 1 runs the controls, core 0 everything else, so web traffic cannot delay them.

use crate::buttons::Buttons;
use crate::config::{Config, LEVERS, Lamps};
use crate::curve::ForceCurve;
use crate::health::Health;
use crate::lever::LeverConfig;
use crate::module::ModuleId;
use crate::motor::ActiveCurve;
use crate::state::InputState;
use crate::time::{Duration, Instant, millis, seconds, since};
use heapless::Vec;

/// What the driver did with the menu knob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobAction {
    Turned(i32),
    /// While it was held down.
    PushedAndTurned(i32),
    Pressed,
    Held,
}

#[derive(Debug, Clone, Copy)]
struct KnobEvent {
    action: KnobAction,
    at: Instant,
}

/// Lights the lamps without the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LampTest {
    /// The first lamps of the desk. The port still limits them.
    First(usize),
    One(Buttons),
}

#[derive(Debug, Clone, Copy)]
struct RunningTest {
    test: LampTest,
    began: Instant,
}

/// The curve of the haptics editor on a lever.
#[derive(Debug, Clone, Copy)]
struct Session {
    curve: ActiveCurve,
    began: Instant,
}

/// Core 0 tells several times a second how things are. Without a word no curve is used.
#[derive(Debug, Clone, Copy)]
struct Heartbeat {
    at: Instant,
    situation: Situation,
}

/// For the curves of the haptics editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situation {
    /// `CabBridge` is not connected.
    Alone,
    /// A game runs, or the levers are being calibrated.
    Busy,
    Idle,
}

/// Always used under a lock, and only for a moment.
#[derive(Debug, Clone)]
pub struct Shared {
    // From core 0.
    levers: [Option<LeverConfig>; LEVERS],
    direction: Option<ModuleId>,
    lit: Buttons,
    lamps: Lamps,
    test: Option<RunningTest>,
    /// Settings the headlight knob can reach.
    knob_positions: u8,
    scan: bool,
    curves: [Option<Session>; LEVERS],
    last_curve: u32,
    heartbeat: Option<Heartbeat>,
    // From core 1.
    state: InputState,
    health: Health,
    /// In their order.
    knob: Vec<KnobEvent, 16>,
}

/// How the cores reach it.
pub trait Exchange {
    fn with<R>(&self, work: impl FnOnce(&mut Shared) -> R) -> R;
}

/// What core 1 takes over in every round.
#[derive(Debug, Clone, Copy)]
pub struct Wishes {
    pub levers: [Option<LeverConfig>; LEVERS],
    pub direction: Option<ModuleId>,
    pub lit: Buttons,
    pub lamps: Lamps,
    pub test: Option<LampTest>,
    pub knob_positions: u8,
    pub scan: bool,
}

impl Shared {
    const LAMP_TEST: Duration = seconds(120);
    const TRIAL: Duration = seconds(5);
    const HEARTBEAT: Duration = millis(1200);
    const KNOB_AGE: Duration = seconds(1);

    pub fn new(config: &Config) -> Self {
        Self {
            levers: config.levers,
            direction: config.direction,
            lit: Buttons::empty(),
            lamps: config.lamps,
            test: None,
            knob_positions: 8,
            scan: false,
            curves: [None; LEVERS],
            last_curve: 0,
            heartbeat: None,
            state: InputState::default(),
            health: Health::default(),
            knob: Vec::new(),
        }
    }

    // ---- For core 0

    pub fn state(&self) -> InputState {
        self.state.clone()
    }

    /// How many core 1 has published.
    pub const fn frames(&self) -> u32 {
        self.state.frames
    }

    pub const fn health(&self) -> Health {
        self.health
    }

    pub fn set_lever(&mut self, number: usize, lever: Option<LeverConfig>) {
        if let (Some(to), Some(curve)) = (self.levers.get_mut(number), self.curves.get_mut(number))
        {
            *to = lever;
            *curve = None;
        }
    }

    pub const fn set_direction(&mut self, module: Option<ModuleId>) {
        self.direction = module;
    }

    /// Buttons whose lamp is lit.
    pub const fn set_lit(&mut self, lit: Buttons) {
        self.lit = lit;
    }

    pub const fn set_lamps(&mut self, lamps: Lamps) {
        self.lamps = lamps;
    }

    /// At least 2.
    pub const fn set_knob_positions(&mut self, positions: u8) {
        self.knob_positions = positions;
    }

    /// For two minutes, long enough to measure. Then the game has its lamps back.
    pub fn test_lamps(&mut self, test: Option<LampTest>, now: Instant) {
        self.test = test.map(|test| RunningTest { test, began: now });
    }

    /// Ask every address of the I2C bus. The answers are in the health a quarter of a second later.
    pub const fn scan_bus(&mut self) {
        self.scan = true;
    }

    /// A curve that does not fit the lever ends the one before it, too.
    pub fn set_curve(&mut self, number: usize, curve: Option<ForceCurve>, now: Instant) {
        let lever = self.levers.get(number).copied().flatten();
        let fits = |curve: &ForceCurve| lever.is_some_and(|lever| curve.fits(&lever));
        self.last_curve = self.last_curve.wrapping_add(1);
        let id = self.last_curve;
        if let Some(session) = self.curves.get_mut(number) {
            *session = curve.filter(fits).map(|curve| Session {
                curve: ActiveCurve { id, curve },
                began: now,
            });
        }
    }

    pub const fn beat(&mut self, situation: Situation, now: Instant) {
        self.heartbeat = Some(Heartbeat { at: now, situation });
    }

    /// The oldest thing done with the menu knob. When that is more than a second ago all are dropped, the new ones too:
    /// core 0 stood still, and the driver saw another picture than the one that counts now. A push after a turn that is not
    /// done would use another function than the driver chose.
    pub fn take_knob(&mut self, now: Instant) -> Option<KnobAction> {
        if since(now, self.knob.first()?.at) > Self::KNOB_AGE {
            self.knob.clear();
            return None;
        }
        Some(self.knob.remove(0).action)
    }

    // ---- For core 1

    pub fn wishes(&mut self, now: Instant) -> Wishes {
        self.test = self
            .test
            .filter(|test| since(now, test.began) <= Self::LAMP_TEST);
        self.drop_curves(now);
        Wishes {
            levers: self.levers,
            direction: self.direction,
            lit: self.lit,
            lamps: self.lamps,
            test: self.test.map(|test| test.test),
            knob_positions: self.knob_positions,
            scan: core::mem::take(&mut self.scan),
        }
    }

    fn drop_curves(&mut self, now: Instant) {
        let fresh = |beat: &Heartbeat| since(now, beat.at) <= Self::HEARTBEAT;
        let situation = self.heartbeat.filter(fresh).map(|beat| beat.situation);
        for session in &mut self.curves {
            *session = session.filter(|session| {
                let trial = session.curve.curve.settings().trial;
                match situation {
                    None | Some(Situation::Alone) => false,
                    Some(Situation::Busy) => !trial,
                    Some(Situation::Idle) => !trial || since(now, session.began) < Self::TRIAL,
                }
            });
        }
    }

    /// Takes over a curve only when it is another one, since a curve is half a kilobyte.
    pub fn copy_curves(&self, to: &mut [Option<ActiveCurve>; LEVERS]) {
        for (to, session) in to.iter_mut().zip(&self.curves) {
            let new = session.as_ref().map(|session| &session.curve);
            if new.map(|curve| curve.id) != to.as_ref().map(|curve| curve.id) {
                *to = new.copied();
            }
        }
    }

    /// The motor cannot use this curve any more.
    pub fn end_curve(&mut self, id: u32) {
        for session in &mut self.curves {
            *session = session.filter(|session| session.curve.id != id);
        }
    }

    pub fn publish(&mut self, state: InputState, health: Health) {
        let frames = self.state.frames.wrapping_add(1);
        self.state = InputState { frames, ..state };
        self.health = health;
    }

    pub fn add_knob(&mut self, action: KnobAction, now: Instant) {
        use KnobAction::{PushedAndTurned, Turned};
        match (self.knob.last_mut().map(|last| &mut last.action), action) {
            (Some(Turned(sum)), Turned(more))
            | (Some(PushedAndTurned(sum)), PushedAndTurned(more)) => *sum += more,
            // Full: the driver turns and pushes faster than the screen can follow.
            _ => drop(self.knob.push(KnobEvent { action, at: now })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Layout;
    use crate::curve::CurveSettings;
    use crate::feels::Feel;
    use crate::lever::{Raw, Source};
    use crate::units::Percent;
    use alloc::format;
    use alloc::string::String;
    use alloc::vec::Vec;

    const fn at(ms: u64) -> Instant {
        Instant::from_ticks(ms * 1000)
    }

    fn curve(trial: bool) -> ForceCurve {
        let settings = CurveSettings {
            base: Feel::S1,
            strength: Percent::FULL,
            damping: Percent::ZERO,
            trial,
        };
        // The force of S1 as it is.
        let points = Feel::S1.table().points.iter();
        let points = points.map(|p| format!("{0}:{1}:{1}", p.deg, p.newton));
        let points: Vec<String> = points.collect();
        ForceCurve::parse(&points.join(","), settings).unwrap()
    }

    fn desk() -> Shared {
        let mut config = Config::new(Layout::Platform);
        let lever = config.levers[0].as_mut().unwrap();
        assert!(matches!(lever.source, Source::Module(_)));
        lever.low = Some(Raw(6223));
        lever.high = Some(Raw(10161));
        lever.find_neutral();
        Shared::new(&config)
    }

    fn used(shared: &mut Shared, ms: u64) -> bool {
        shared.wishes(at(ms));
        let mut curves = [None; LEVERS];
        shared.copy_curves(&mut curves);
        curves[0].is_some()
    }

    #[test]
    fn a_curve_ends_with_the_app_and_a_trial_after_five_seconds() {
        let mut shared = desk();
        shared.set_curve(0, Some(curve(false)), at(0));
        assert!(!used(&mut shared, 0), "nobody said that the app is there");
        shared.beat(Situation::Idle, at(0));
        shared.set_curve(0, Some(curve(false)), at(0));
        assert!(used(&mut shared, 1200));
        shared.beat(Situation::Busy, at(1200));
        assert!(used(&mut shared, 2400) && !used(&mut shared, 2401));

        shared.set_curve(0, Some(curve(true)), at(3000));
        (3000..7999).step_by(500).for_each(|ms| {
            shared.beat(Situation::Idle, at(ms));
            assert!(used(&mut shared, ms));
        });
        assert!(!used(&mut shared, 8000));
        shared.set_curve(0, Some(curve(true)), at(8000));
        shared.beat(Situation::Busy, at(8000));
        assert!(!used(&mut shared, 8000), "a game ends a trial");
    }

    #[test]
    fn another_lever_setting_ends_its_curve() {
        let mut shared = desk();
        shared.beat(Situation::Idle, at(0));
        shared.set_curve(0, Some(curve(false)), at(0));
        assert!(used(&mut shared, 1));
        let lever = shared.wishes(at(1)).levers[0];
        shared.set_lever(0, lever);
        assert!(!used(&mut shared, 2));
    }

    #[test]
    fn what_the_knob_did_keeps_its_order_and_gets_old_together() {
        let mut shared = desk();
        for (action, ms) in [
            (KnobAction::Turned(1), 0),
            (KnobAction::Turned(2), 100),
            (KnobAction::Pressed, 900),
            (KnobAction::Turned(-1), 950),
        ] {
            shared.add_knob(action, at(ms));
        }
        assert_eq!(shared.take_knob(at(1000)), Some(KnobAction::Turned(3)));
        assert_eq!(shared.take_knob(at(1000)), Some(KnobAction::Pressed));
        shared.add_knob(KnobAction::Pressed, at(1900));
        assert_eq!(shared.take_knob(at(1951)), None);
        assert_eq!(shared.take_knob(at(1951)), None, "the new one too");
    }
}
