//! The motors of the lever modules against simulated chips.
#![expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "a test ends at its first fault"
)]

use cab_bridge_firmware::feels::Feel;
use cab_bridge_firmware::haptic::{ChipPosition, FORCE_MAX, GRIP, RATIO, Temperature, WEAK};
use cab_bridge_firmware::lever::{
    Ends, LeverConfig, LeverKind, MOTOR_TEETH, Position, ROTOR_TEETH, Raw, Source,
};
use cab_bridge_firmware::module::{ModuleId, ModuleSet, Place, Side};
use cab_bridge_firmware::motor::{MotorFault, MotorOrders, MotorState, Outputs};
use cab_bridge_firmware::motors::Motors;
use cab_bridge_firmware::time::Instant;
use cab_bridge_firmware::tmc::{ErrorFlags, Parameter};
use cab_bridge_simulator::chip::{Chip, Damage};
use cab_bridge_simulator::lever::{COGGING, Flaws, Hand, Lever, MARKS, STOP, UNITS};
use cab_bridge_simulator::ribbons::Ribbons;

const LEFT: ModuleId = ModuleId::LEFT_FIRST;
const BESIDE: ModuleId = ModuleId::new(Side::Left, Place::Second);
const RIGHT: ModuleId = ModuleId::new(Side::Right, Place::First);

/// Raw value of an angle on a lever whose mark is at 5 degrees.
fn raw_at(degrees: f64) -> Raw {
    #[expect(clippy::cast_possible_truncation, reason = "within the travel")]
    let position = ((degrees - 5.0) * UNITS) as i32;
    ChipPosition(position).raw()
}

struct Rig(Motors<Ribbons>);

impl Rig {
    fn new(feel: Option<Feel>) -> Self {
        let mut rig = Self(Motors::new(Ribbons::default()));
        rig.order(LEFT, feel);
        rig.order(RIGHT, feel);
        rig
    }

    /// Calibrated as a user does it: the low end of a brake is away from the driver.
    fn order(&mut self, id: ModuleId, feel: Option<Feel>) {
        let brake = feel.is_some_and(|feel| feel.table().kind == LeverKind::Brake);
        let low = if brake { STOP } else { -STOP };
        let orders = self.orders(id);
        orders.wanted = true;
        orders.haptics.feel = feel;
        orders.ends = Some(Ends {
            low: raw_at(low),
            high: raw_at(-low),
        });
    }

    fn orders(&mut self, id: ModuleId) -> &mut MotorOrders {
        self.0.module_mut(id).orders_mut()
    }

    fn ribbons(&mut self) -> &mut Ribbons {
        self.0.wires()
    }

    fn chip(&mut self, id: ModuleId) -> &mut Chip {
        self.ribbons().chip(id)
    }

    fn lever(&mut self, id: ModuleId) -> &mut Lever {
        &mut self.chip(id).lever
    }

    fn state(&self, id: ModuleId) -> MotorState {
        self.0.module(id).view().state
    }

    fn fault(&self, id: ModuleId) -> MotorFault {
        self.0.module(id).view().fault
    }

    fn knows_angle(&self, id: ModuleId) -> bool {
        self.0.module(id).position().is_some()
    }

    fn runs(&self, id: ModuleId) -> bool {
        self.state(id) == MotorState::Running && self.fault(id) == MotorFault::None
    }

    fn clock(&mut self) -> Instant {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "microseconds from 0 on"
        )]
        let now = self.ribbons().now() as u64;
        Instant::from_ticks(now)
    }

    /// Core 1 is away for `pause` microseconds between two rounds.
    fn go_with(&mut self, seconds: f64, pause: usize) {
        let end = self.ribbons().now() + seconds * 1e6;
        while self.ribbons().now() < end {
            let now = self.clock();
            self.0.poll(now);
            (0..pause.div_ceil(50)).for_each(|_| self.ribbons().step());
        }
    }

    fn go(&mut self, seconds: f64) {
        self.go_with(seconds, 100);
    }

    fn start(&mut self, seconds: f64) {
        let now = self.clock();
        self.0.power(true, now);
        self.go(seconds);
    }

    fn started(feel: Option<Feel>) -> Self {
        let mut rig = Self::new(feel);
        rig.start(8.0);
        rig
    }
}

/// The force of a table at an angle in N.
fn table_force(feel: Feel, degrees: f64) -> f64 {
    let points = feel.table().points;
    let at = degrees * 100.0;
    let parts = points.len() - 2;
    let part = (0..parts).find(|i| at <= f64::from(points[i + 1].deg));
    let (a, b) = (
        points[part.unwrap_or(parts)],
        points[part.unwrap_or(parts) + 1],
    );
    let slope = f64::from(b.newton - a.newton) / f64::from(b.deg - a.deg);
    (f64::from(a.newton) + (at - f64::from(a.deg)) * slope) / 100.0
}

/// It finds its zero, is put somewhere and let go, and comes to rest where its table holds it.
fn check_feel(feel: Feel, pause: usize) {
    let mut rig = Rig::new(Some(feel));
    if pause > 100 {
        // When more of it than the pad sits in the motor.
        rig.lever(LEFT).friction *= 4.0 / 3.0;
    }
    rig.start(8.0);
    assert!(rig.runs(LEFT) && rig.knows_angle(LEFT));
    for from in [-39.0, -31.0, -24.0, -11.0, -2.0, 3.0, 14.0, 27.0, 38.0] {
        rig.lever(LEFT).hand = Hand::Holds(from);
        rig.go_with(0.4, pause);
        rig.lever(LEFT).hand = Hand::Away;
        rig.go_with(1.2, pause);
        let places: Vec<f64> = (0..30)
            .map(|_| {
                rig.go_with(0.01, pause);
                rig.lever(LEFT).degrees
            })
            .collect();
        let low = places.iter().copied().fold(f64::MAX, f64::min);
        let high = places.iter().copied().fold(f64::MIN, f64::max);
        assert!(high - low < 0.1, "{feel:?} trembles from {low} to {high}");
        // It rests where friction and the magnets of the motor can hold it, or at a stop.
        let lever = *rig.lever(LEFT);
        let left = table_force(feel, lever.degrees).abs();
        let holds = (lever.friction + f64::from(RATIO) * COGGING) / f64::from(GRIP) + 0.05;
        assert!(
            left < holds || lever.degrees.abs() > 43.5,
            "{feel:?} from {from}"
        );
        let seen = rig.0.module(LEFT).position().unwrap().raw();
        assert!(seen.0.abs_diff(raw_at(lever.degrees).0) <= 2);
    }
    assert!(rig.lever(LEFT).most <= f64::from(FORCE_MAX) * 1.01);
}

#[test]
fn every_feel_comes_to_rest() {
    std::thread::scope(|scope| {
        for feel in Feel::ALL {
            for pause in [100, 1000] {
                scope.spawn(move || check_feel(feel, pause));
            }
        }
    });
}

/// The gate of the Impuls at the end of normal braking: let go near it, the lever falls in, and there it brakes fully
/// without the emergency brake.
#[test]
fn the_gate_before_the_emergency_brake_holds_at_full_service() {
    let mut config = LeverConfig::new(Source::Module(LEFT), LeverKind::Drive);
    config.low = Some(raw_at(-STOP));
    config.high = Some(raw_at(STOP));
    assert!(config.find_neutral());
    let mut rig = Rig::started(Some(Feel::S1));
    for from in [-30.2, -31.0, -32.5] {
        rig.lever(LEFT).hand = Hand::Holds(from);
        rig.go(0.4);
        rig.lever(LEFT).hand = Hand::Away;
        rig.go(1.2);
        let at = rig.lever(LEFT).degrees;
        assert!((-32.0..-30.9).contains(&at), "from {from} to {at}");
        assert_eq!(config.position(raw_at(at)), Some(Position::MIN));
        assert!(!config.at_emergency(raw_at(at), false));
    }
}

#[test]
fn it_finds_its_zero_wherever_it_is() {
    for at in [-43.0, -30.0, -10.0, 4.0, 5.0, 6.0, 30.0, 43.0] {
        for mark in [5.0, -30.0] {
            let mut rig = Rig::new(None);
            rig.lever(LEFT).degrees = at;
            rig.lever(LEFT).mark = mark;
            rig.start(0.0);
            // Over 0.1 s: between two steps of its magnets the motor jumps.
            let mut fastest = 0.0_f64;
            for _ in 0..150 {
                let before = rig.lever(LEFT).degrees;
                rig.go(0.1);
                let now = rig.lever(LEFT).degrees;
                fastest = fastest.max((now - before).abs() / 0.1);
                if let Some(position) = rig.0.module(LEFT).position() {
                    let real = (now - mark) * UNITS;
                    assert!((real - f64::from(position.0)).abs() < 3000.0, "too early");
                }
            }
            assert_eq!(rig.state(LEFT), MotorState::Running);
            // Without a feel nothing takes its weight off: near an end it sinks onto the stop afterwards.
            assert!((rig.lever(LEFT).degrees - at).abs() < 4.0);
            assert!(at.abs() > 40.0 || fastest < 30.0);
            assert!(rig.lever(LEFT).most <= f64::from(WEAK) * 1.01);
        }
    }
}

#[test]
fn a_hand_stops_the_search() {
    let mut rig = Rig::new(None);
    rig.lever(LEFT).degrees = -10.0;
    rig.lever(LEFT).hand = Hand::Holds(-10.0);
    rig.start(6.0);
    assert_eq!(
        (rig.state(LEFT), rig.fault(LEFT)),
        (MotorState::Resting, MotorFault::Held)
    );
    assert!(!rig.knows_angle(LEFT) && rig.lever(LEFT).most <= f64::from(WEAK) * 1.01);
    assert_eq!(rig.state(RIGHT), MotorState::Running);
    rig.go(2.0);
    assert!(rig.lever(LEFT).current.abs() < 0.001);
    rig.lever(LEFT).hand = Hand::Away;
    rig.go(14.0);
    assert!(rig.runs(LEFT));
}

/// The motor pushes the wrong way and carries the lever over its mark: that is no zero to work with, and never the full force.
#[test]
fn a_motor_that_pushes_the_wrong_way_is_no_motor() {
    for from in [6.0, 7.0, 7.9, 20.0] {
        let mut rig = Rig::new(Some(Feel::S1));
        rig.chip(LEFT).damage.turned = true;
        rig.lever(LEFT).degrees = from;
        rig.start(8.0);
        assert_ne!(rig.state(LEFT), MotorState::Running);
        assert_eq!(rig.fault(LEFT), MotorFault::WrongWay);
        assert!(rig.lever(LEFT).most <= f64::from(WEAK) * 1.01);
    }
}

/// It shows its mark at once and never moves: no zero, and no angle for the game.
#[test]
fn an_unplugged_encoder_gives_no_angle() {
    let mut rig = Rig::new(None);
    rig.chip(LEFT).damage.unplugged = true;
    rig.lever(LEFT).degrees = 30.0;
    rig.start(8.0);
    assert!(!rig.knows_angle(LEFT) && rig.fault(LEFT) == MotorFault::Held);
    assert_eq!(rig.state(RIGHT), MotorState::Running);
}

/// Every tooth of the belt once around the motor: the mark is found when it lies in the travel, and named when it does not.
#[test]
fn the_mark_is_found_or_named() {
    for tooth in 0..MOTOR_TEETH {
        let mut rig = Rig::new(None);
        let mark = -44.0 + f64::from(tooth) * 360.0 / f64::from(ROTOR_TEETH);
        rig.lever(LEFT).mark = mark;
        let marks = [-1.0, 0.0, 1.0].map(|turn| mark + turn * MARKS);
        let inside = marks.iter().any(|mark| mark.abs() < STOP);
        rig.start(15.0);
        assert_eq!(rig.knows_angle(LEFT), inside, "tooth {tooth}");
        assert_eq!(rig.fault(LEFT) == MotorFault::NoZeroMark, !inside);
    }
}

#[test]
fn it_stops_looking_after_the_third_time() {
    let mut rig = Rig::new(None);
    rig.lever(LEFT).mark = 45.0;
    rig.start(60.0);
    let stayed = rig.lever(LEFT).degrees;
    rig.go(20.0);
    assert_eq!(rig.lever(LEFT).degrees, stayed);
    assert_eq!(
        (rig.state(LEFT), rig.fault(LEFT)),
        (MotorState::Resting, MotorFault::NoZeroMark)
    );
    assert!(!rig.knows_angle(LEFT) && rig.lever(LEFT).current.abs() < 0.001);
}

/// The motor is off, the angle unknown, the other side does not notice. It comes back by itself.
#[test]
fn a_cut_ribbon_stops_one_side_only() {
    let mut rig = Rig::started(Some(Feel::S1));
    let lost = rig.0.module(RIGHT).view().lost;
    rig.ribbons().cut(Side::Left, true);
    rig.go(0.05);
    assert_eq!(
        (rig.state(LEFT), rig.fault(LEFT)),
        (MotorState::Absent, MotorFault::Silent)
    );
    assert!(!rig.knows_angle(LEFT) && rig.0.module(LEFT).pressed().is_empty());
    rig.go(3.0);
    assert!(rig.runs(RIGHT) && rig.knows_angle(RIGHT));
    assert_eq!(rig.0.module(RIGHT).view().lost, lost);
    rig.ribbons().cut(Side::Left, false);
    rig.go(9.0);
    assert!(rig.runs(LEFT));
}

/// Both go on, and nobody speaks slowly beside a running one.
#[test]
fn two_modules_survive_a_short_break() {
    let mut rig = Rig::new(Some(Feel::S1));
    rig.ribbons().plug(BESIDE, true);
    rig.order(BESIDE, Some(Feel::S10));
    rig.start(9.0);
    rig.ribbons().cut(Side::Left, true);
    rig.go(0.1);
    assert!(!rig.0.module(LEFT).present() && !rig.0.module(BESIDE).present());
    rig.ribbons().cut(Side::Left, false);
    rig.go(9.0);
    assert!(rig.runs(LEFT) && rig.runs(BESIDE));
    assert_eq!(rig.ribbons().slow_talk(), 0);
}

/// A module that gets its supply back at any moment of the search is found as the one it was.
#[test]
fn a_module_that_comes_back_is_the_one_it_was() {
    for i in 0..25 {
        let mut rig = Rig::started(Some(Feel::S1));
        rig.ribbons().plug(LEFT, false);
        rig.go(1.5 + f64::from(i) * 0.05);
        rig.ribbons().plug(LEFT, true);
        rig.go(11.0);
        assert!(rig.runs(LEFT));
        assert_eq!(
            rig.0.found(),
            ModuleSet::from(LEFT) | ModuleSet::from(RIGHT)
        );
    }
}

/// Only the answers are lost. It is told to let go, or its neighbour's talk could keep it at an old place.
#[test]
fn a_module_nobody_hears_lets_go() {
    let mut rig = Rig::new(Some(Feel::S1));
    rig.ribbons().plug(BESIDE, true);
    rig.order(BESIDE, Some(Feel::S10));
    rig.chip(LEFT).damage.nosy = true;
    rig.start(9.0);
    rig.lever(LEFT).hand = Hand::Holds(2.0);
    rig.go(0.5);
    assert!(rig.chip(LEFT).asked.abs() > 0.1);
    rig.chip(LEFT).damage.mute = true;
    rig.go(0.1);
    assert!(!rig.0.module(LEFT).present() && !rig.chip(LEFT).drives());
    assert_eq!(rig.chip(LEFT).asked, 0.0);
    assert!(rig.runs(BESIDE));
}

/// It answers every question, so only the time tells that nothing will come of it.
#[test]
fn a_module_that_never_gets_ready_does_not_hold_up_its_neighbours() {
    for spoil in [
        (|damage| damage.uncalibrated = true) as fn(&mut Damage),
        |damage| damage.no_clock = true,
    ] {
        let mut rig = Rig::new(Some(Feel::S1));
        rig.ribbons().plug(BESIDE, true);
        rig.order(BESIDE, Some(Feel::S10));
        spoil(&mut rig.chip(LEFT).damage);
        rig.start(12.0);
        assert!(rig.runs(BESIDE));
        assert!(!rig.runs(LEFT));
        // One without a clock stays in its bootloader, where a second try cannot reach it.
        assert!([MotorFault::Refused, MotorFault::Silent].contains(&rig.fault(LEFT)));
    }
}

#[test]
fn a_refused_lamp_does_not_hide_a_hot_motor() {
    let mut rig = Rig::new(Some(Feel::S1));
    rig.chip(LEFT).damage.pinless = true;
    rig.orders(LEFT).outputs = Outputs::LAMP_1;
    rig.start(8.0);
    assert_eq!(rig.state(LEFT), MotorState::Running);
    rig.chip(LEFT).temperature = i32::from(Temperature::STOP.0) + 50;
    rig.go(0.5);
    assert_eq!(rig.fault(LEFT), MotorFault::MotorHot);
}

/// Core 1 stands still and nobody keeps the chip awake: it lets go by itself.
#[test]
fn a_chip_without_the_pico_lets_go() {
    let mut rig = Rig::started(Some(Feel::S1));
    rig.lever(LEFT).hand = Hand::Holds(2.0);
    rig.go(0.5);
    assert!(rig.lever(LEFT).current.abs() > 0.1);
    (0..1000).for_each(|_| rig.ribbons().step());
    assert!(rig.lever(LEFT).current.abs() < 0.001);
    assert_ne!(rig.chip(LEFT).errors & ErrorFlags::HEARTBEAT.bits(), 0);
    rig.lever(LEFT).hand = Hand::Away;
    rig.go(9.0);
    assert!(rig.runs(LEFT));
}

/// While the flash is written core 1 only sends the prepared frames: no force, but the chips stay awake.
#[test]
fn the_vigil_keeps_the_chips_awake_without_a_force() {
    use cab_bridge_firmware::motors::MotorWires as _;
    let mut rig = Rig::started(Some(Feel::S1));
    rig.lever(LEFT).hand = Hand::Holds(2.0);
    rig.go(0.5);
    let frames: Vec<_> = rig.0.stand_still(Side::Left).collect();
    assert_eq!(frames.len(), 1);
    for _ in 0..50 {
        rig.ribbons().send(Side::Left, &frames[0], true);
        (0..160).for_each(|_| rig.ribbons().step());
    }
    assert!(rig.lever(LEFT).current.abs() < 0.001 && rig.chip(LEFT).errors == 0);
    let now = rig.clock();
    rig.0.go_on(now);
    rig.go(0.1);
    assert!(rig.runs(LEFT) && rig.lever(LEFT).current.abs() > 0.05);
}

#[test]
fn after_a_pause_no_old_target_goes_out() {
    let mut rig = Rig::started(Some(Feel::S1));
    let hurried = (0..1000).any(|_| {
        rig.go_with(50e-6, 50);
        rig.0.module(LEFT).in_hurry()
    });
    assert!(hurried);
    let now = rig.clock();
    rig.0.go_on(now);
    assert!(!rig.0.module(LEFT).in_hurry());
}

/// Core 1 pauses for 30 ms right before a frame goes out, again and again: no module is thrown away for that.
#[test]
fn a_pause_costs_no_module() {
    let mut rig = Rig::started(Some(Feel::S1));
    for i in 0..40 {
        let now = rig.clock();
        rig.0.poll(Instant::from_ticks(now.as_ticks() - 30_000));
        rig.go(0.02 + f64::from(i) * 50e-6);
        assert!(rig.runs(LEFT) && rig.0.module(RIGHT).present());
    }
}

/// Everything is off at once, and that is no fault of a module.
#[test]
fn without_supply_everything_is_off() {
    let mut rig = Rig::started(Some(Feel::S1));
    let now = rig.clock();
    rig.0.power(false, now);
    assert_eq!(
        (rig.state(LEFT), rig.fault(LEFT)),
        (MotorState::Absent, MotorFault::None)
    );
    let ribbons = rig.ribbons();
    assert!(!ribbons.line(Place::First) && !ribbons.line(Place::Second));
    rig.start(8.0);
    assert!(rig.runs(LEFT) && rig.runs(RIGHT));
}

#[test]
fn an_empty_side_costs_nothing() {
    let mut rig = Rig::new(Some(Feel::S1));
    rig.ribbons().plug(RIGHT, false);
    *rig.orders(RIGHT) = MotorOrders::default();
    rig.start(8.0);
    assert!(rig.runs(LEFT) && rig.0.searched());
    assert_eq!(rig.0.found(), LEFT.into());
}

#[test]
fn four_modules_are_quick_enough() {
    let mut rig = Rig::new(Some(Feel::S1));
    for side in [Side::Left, Side::Right] {
        let second = ModuleId::new(side, Place::Second);
        rig.ribbons().plug(second, true);
        rig.order(second, Some(Feel::S10));
    }
    rig.start(9.0);
    assert_eq!(rig.0.found(), ModuleSet::all());
    assert!(ModuleId::ALL.iter().all(|id| rig.runs(*id)));
    // A hand turns the lever, so every sample is another one.
    let (mut last, mut since, mut longest) = (rig.0.module(LEFT).view().reads, 0, 0);
    for _ in 0..20_000 {
        rig.go(0.0001);
        let reads = rig.0.module(LEFT).view().reads;
        since = if reads == last { since + 1 } else { 0 };
        longest = longest.max(since);
        last = reads;
    }
    assert!(longest < 50, "{longest} times 0.1 ms without a word");
}

/// They answer together, and no motor moves.
#[test]
fn two_modules_with_the_same_number_are_named() {
    let mut rig = Rig::new(Some(Feel::S1));
    let twin = rig.chip(BESIDE);
    twin.there = true;
    twin.second = false;
    twin.temperature = 14_000;
    rig.start(3.0);
    assert!(rig.fault(LEFT) == MotorFault::Garbled && !rig.knows_angle(LEFT));
    assert!(rig.lever(LEFT).most == 0.0 && rig.lever(BESIDE).most == 0.0);
    assert_ne!(rig.state(RIGHT), MotorState::Absent);
}

#[test]
fn every_fault_takes_the_force_of_its_own_lever() {
    let check = |wanted, angle, break_it: fn(&mut Rig)| {
        let mut rig = Rig::started(Some(Feel::S1));
        rig.lever(LEFT).hand = Hand::Holds(2.0);
        rig.go(0.5);
        break_it(&mut rig);
        rig.go(0.3);
        assert_eq!(rig.fault(LEFT), wanted);
        assert_eq!(rig.knows_angle(LEFT), angle, "{wanted:?}");
        assert!(rig.lever(LEFT).current.abs() < 0.001, "{wanted:?}");
        assert!(rig.runs(RIGHT));
    };
    check(MotorFault::SensorBroken, true, |rig| {
        rig.chip(LEFT).temperature = 20;
    });
    check(MotorFault::MotorHot, true, |rig| {
        rig.chip(LEFT).temperature = 31_200;
    });
    check(MotorFault::Driver, true, |rig| {
        rig.chip(LEFT).damage.shorted = true;
    });
    check(MotorFault::Restarted, false, |rig| {
        rig.chip(LEFT).offset += 40 * 36_408;
        rig.go(0.01);
    });
    check(MotorFault::Range, true, |rig| {
        rig.orders(LEFT).ends.as_mut().unwrap().high.0 -= 400;
    });
    check(MotorFault::Charger, false, |rig| {
        rig.orders(LEFT).power = false;
    });
    // A shorted sensor reads higher than any motor gets. The chip sees it too and may be first.
    check(MotorFault::SensorShorted, true, |rig| {
        rig.chip(LEFT).temperature = 32_750;
    });
}

/// Three tries, then none.
#[test]
fn a_short_from_the_start_on_is_left_alone() {
    let mut rig = Rig::new(Some(Feel::S1));
    rig.chip(LEFT).damage.shorted = true;
    rig.start(60.0);
    assert_eq!(
        (rig.state(LEFT), rig.fault(LEFT)),
        (MotorState::Resting, MotorFault::Driver)
    );
    assert!(!rig.knows_angle(LEFT));
    rig.chip(LEFT).damage.shorted = false;
    rig.chip(LEFT).errors = 0;
    rig.go(30.0);
    assert_eq!(rig.state(LEFT), MotorState::Resting);
}

#[test]
fn a_motor_that_cooled_down_works_again() {
    let mut rig = Rig::started(Some(Feel::S1));
    for (temperature, fault) in [
        (31_200, MotorFault::MotorHot),
        (29_000, MotorFault::MotorHot),
        (27_000, MotorFault::None),
    ] {
        rig.chip(LEFT).temperature = temperature;
        rig.go(0.3);
        assert_eq!(rig.fault(LEFT), fault, "{temperature}");
    }
}

#[test]
fn buttons_and_lamps_work_without_the_motor() {
    let mut rig = Rig::new(None);
    rig.orders(LEFT).wanted = false;
    rig.start(2.0);
    rig.chip(LEFT).contacts = 0b101;
    rig.orders(LEFT).outputs = Outputs::LAMP_2 | Outputs::GLOW;
    rig.go(0.1);
    assert_eq!(rig.0.module(LEFT).pressed().bits(), 0b101);
    assert!(rig.chip(LEFT).lamps == 0b1010 && rig.lever(LEFT).most == 0.0);
    rig.orders(LEFT).outputs = Outputs::empty();
    rig.chip(LEFT).contacts = 0;
    rig.go(0.1);
    assert!(rig.0.module(LEFT).pressed().is_empty() && rig.chip(LEFT).lamps == 0);
    assert_eq!(rig.chip(LEFT).get(Parameter::CommutationMode), 0);
}

/// How uneven a slow pull through free travel feels: the force of the hand beside the table, root mean square in N.
fn unevenness(rig: &mut Rig, feel: Feel, pause: usize) -> f64 {
    rig.lever(LEFT).hand = Hand::Holds(8.0);
    rig.go_with(1.5, pause);
    let offs: Vec<f64> = (0..1500)
        .map(|step| {
            let at = 8.0 + f64::from(step) * 0.004;
            rig.lever(LEFT).hand = Hand::Holds(at);
            rig.go_with(0.002, pause);
            let lever = *rig.lever(LEFT);
            let hand = 60.0 * (at - lever.degrees).to_radians() - 0.3 * lever.speed;
            hand / f64::from(GRIP) + table_force(feel, lever.degrees)
        })
        // Until the lever moves with the hand.
        .skip(300)
        .collect();
    let mean = offs.iter().sum::<f64>() / 1200.0;
    f64::sqrt(offs.iter().map(|off| (off - mean).powi(2)).sum::<f64>() / 1200.0)
}

/// A motor with these magnets, and what is left of them at the grip in N after the lever has found its zero.
fn left_of(magnets: f64, change: impl Fn(&mut Lever), pause: usize) -> f64 {
    let mut rig = Rig::new(Some(Feel::S1));
    rig.lever(LEFT).magnets = magnets;
    change(rig.lever(LEFT));
    let now = rig.clock();
    rig.0.power(true, now);
    rig.go_with(12.0, pause);
    assert!(rig.runs(LEFT));
    unevenness(&mut rig, Feel::S1, pause)
}

/// Without the push it would be 0.4 N, wherever the lever starts and whatever it weighs.
#[test]
fn the_motor_pushes_against_its_own_magnets() {
    std::thread::scope(|scope| {
        for from in [-43.0, -30.0, -10.0, 4.0, 5.0, 6.0, 30.0, 43.0] {
            for (heavier, friction, pause) in [
                (1.0, 1.0, 100),
                (0.6, 1.0, 100),
                (1.5, 1.0, 100),
                (1.0, 1.4, 100),
                (1.0, 0.6, 100),
                (1.0, 1.0, 500),
            ] {
                scope.spawn(move || {
                    let change = |lever: &mut Lever| {
                        lever.degrees = from;
                        lever.inertia *= heavier;
                        lever.friction *= friction;
                    };
                    let left = left_of(COGGING, change, pause);
                    assert!(left < 0.3, "{from} {heavier} {friction} {pause}: {left} N");
                });
            }
        }
    });
}

#[test]
fn a_motor_without_magnets_gets_no_push() {
    for from in [-30.0, 5.0, 30.0] {
        let left = left_of(0.0, |lever| lever.degrees = from, 100);
        assert!(left < 0.05, "{from}: {left} N");
    }
}

/// A hand that drags the lever along while it looks for its zero: at worst everything is as without the push.
#[test]
fn a_hand_in_the_search_makes_nothing_worse() {
    for seed in 0..60 {
        let mut rig = Rig::new(Some(Feel::S1));
        rig.lever(LEFT).degrees = -30.0;
        rig.start(0.0);
        for step in 0..100 {
            let pulls = (step * 7 + seed * 5) % 11 < 4;
            let at = rig.lever(LEFT).degrees + f64::from((step + seed) % 3 - 1) * 2.0;
            rig.lever(LEFT).hand = if pulls { Hand::Holds(at) } else { Hand::Away };
            rig.go(0.05);
        }
        rig.lever(LEFT).hand = Hand::Away;
        rig.go(25.0);
        assert!(rig.runs(LEFT));
        let left = unevenness(&mut rig, Feel::S1, 100);
        assert!(left < 0.45, "{seed}: {left} N");
    }
}

/// How uneven a pull through the whole free travel of S4 is in N, over all of it and in the worst six degrees.
fn along(rig: &mut Rig) -> [f64; 2] {
    rig.lever(LEFT).hand = Hand::Holds(-33.0);
    rig.go(2.0);
    let mut parts = vec![];
    for part in 0..12 {
        let offs: Vec<f64> = (0..1000)
            .map(|step| {
                let at = -33.0 + f64::from(part * 1000 + step) * 0.006;
                rig.lever(LEFT).hand = Hand::Holds(at);
                rig.go(0.001);
                let lever = *rig.lever(LEFT);
                (60.0 * (at - lever.degrees).to_radians() - 0.3 * lever.speed) / f64::from(GRIP)
            })
            .collect();
        let mean = offs.iter().sum::<f64>() / 1000.0;
        parts.push(offs.iter().map(|off| (off - mean).powi(2)).sum::<f64>() / 1000.0);
    }
    let all = parts.iter().skip(1).sum::<f64>() / 11.0;
    let worst = parts.iter().skip(1).copied().fold(0.0, f64::max);
    [all.sqrt(), worst.sqrt()]
}

/// Uneven with these flaws. Without the push the lever finds its zero with a perfect motor, so there is nothing to learn.
fn with_flaws(flaws: Flaws, from: f64, push: bool) -> [f64; 2] {
    let mut rig = Rig::new(Some(Feel::S4));
    rig.lever(LEFT).degrees = from;
    rig.lever(LEFT).flaws = flaws;
    if !push {
        rig.lever(LEFT).magnets = 0.0;
        rig.lever(LEFT).flaws = Flaws::default();
    }
    rig.start(12.0);
    assert!(rig.runs(LEFT));
    rig.lever(LEFT).magnets = COGGING;
    rig.lever(LEFT).flaws = flaws;
    along(&mut rig)
}

/// Once each and all together, in the sizes that a motor of this kind may have, and all of them twice as large. The push
/// knows the even wave only: it has to help all the same, and must never make a bad motor worse.
#[test]
fn a_motor_with_flaws_gets_better_not_worse() {
    let none = Flaws::default();
    let all = |size: f64| Flaws {
        once: 0.003 * size,
        twice: 0.003 * size,
        eight: 0.003 * size,
        eccentric: 0.3 * size,
        belt: 0.003 * size,
        coils: 0.03 * size,
    };
    let cases = [
        (
            Flaws {
                once: 0.004,
                ..none
            },
            0.85,
        ),
        (
            Flaws {
                twice: 0.004,
                ..none
            },
            0.85,
        ),
        (
            Flaws {
                eight: 0.004,
                ..none
            },
            0.85,
        ),
        (
            Flaws {
                eccentric: 0.3,
                ..none
            },
            0.85,
        ),
        (
            Flaws {
                belt: 0.004,
                ..none
            },
            0.85,
        ),
        (
            Flaws {
                coils: 0.05,
                ..none
            },
            0.85,
        ),
        (all(1.0), 0.85),
        (all(2.0), 1.05),
    ];
    std::thread::scope(|scope| {
        for (flaws, share) in cases {
            scope.spawn(move || {
                let [all, worst] = with_flaws(flaws, -30.0, false);
                for from in [-43.0, -30.0, -10.0, 4.0, 5.0, 6.0, 30.0, 43.0] {
                    let [left, there] = with_flaws(flaws, from, true);
                    let better = left < share * all && there < share * worst;
                    assert!(
                        better,
                        "{flaws:?} from {from}: {left} of {all} N, {there} of {worst} N"
                    );
                }
            });
        }
    });
}
