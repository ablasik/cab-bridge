//! A finished desk with one lever on each side and everything used once. Every fault is named, and only that one.

use super::*;
use crate::buttons::PANEL_CONTACTS;
use crate::config::Language;
use crate::health::PressWatch;
use crate::lever::{LeverConfig, LeverKind, Raw};
use crate::motor::MotorView;
use crate::state::{BoardState, LeverState, MotorViews, SupplyState};
use crate::supply::PortRegisters;
use crate::time::{Instant, micros};

const DRIVE: ModuleId = ModuleId::LEFT_FIRST;
const BRAKE: ModuleId = ModuleId::new(Side::Right, Place::First);
const CHIPS: [u8; 5] = [CONTACTS, PORT, SUPPLY_PINS, 0x44, 0x45];

struct Desk {
    config: Config,
    state: InputState,
    health: Health,
    system: SystemHealth,
}

const fn at(ms: u64) -> Instant {
    Instant::from_ticks(ms * 1000)
}

fn answering(chips: &[u8]) -> BusScan {
    let mut bus = BusScan::default();
    for chip in chips {
        bus.set(*chip);
    }
    bus
}

fn without(gone: &[u8]) -> BusScan {
    let left = CHIPS.into_iter().filter(|chip| !gone.contains(chip));
    answering(&left.collect::<Vec<_>>())
}

/// A second of moving and some of rest, in which the reading jumps by `noise`.
fn moved(noise: u16) -> crate::health::LeverWatch {
    let mut watch = crate::health::LeverWatch::default();
    for ms in 0..1000 {
        watch.add(Source::Angle, Raw(ms), at(ms.into()));
    }
    for ms in 1000..4000 {
        let raw = Raw(1000 + ms % 2 * noise);
        watch.add(Source::Angle, raw, at(ms.into()));
    }
    watch
}

fn pressed<C: Flags + Copy + Default>(worked: C) -> PressWatch<C> {
    let mut watch = PressWatch::default();
    watch.update(worked, at(0));
    watch.update(C::empty(), at(1));
    watch
}

fn stuck<C: Flags + Copy + Default>(contacts: C) -> PressWatch<C> {
    let mut watch = PressWatch::default();
    watch.update(C::all(), at(0));
    for ms in 1..21_000 {
        watch.update(contacts, at(ms));
    }
    watch
}

fn rounds(rate: u64) -> LoopWatch {
    let mut watch = LoopWatch::default();
    for round in 0..=rate {
        watch.add(micros(400), Instant::from_ticks(round * 1_000_000 / rate));
    }
    watch
}

/// Three bytes on, a field of ten bits is at 10 to 19.
const fn field(value: u32) -> [u8; 4] {
    (value << 10).to_le_bytes()
}

const RUNNING: MotorView = MotorView {
    state: MotorState::Running,
    fault: MotorFault::None,
    refused: None,
    temperature: None,
    reads: 100_000,
    lost: 0,
};

impl Desk {
    fn new() -> Self {
        let modules = ModuleSet::from(DRIVE) | ModuleSet::from(BRAKE);
        let mut config = Config::new(Layout::Platform);
        config.assign_modules(modules);
        config.language = Language::English;
        for lever in config.levers.iter_mut().flatten() {
            lever.low = Some(Raw(5100));
            lever.high = Some(Raw(9038));
            if lever.kind == LeverKind::Drive {
                lever.center_drive();
            }
        }
        let mut state = InputState {
            board: BoardState {
                desk: true,
                power: true,
                expander: true,
            },
            supply: SupplyState {
                port: Millivolts(20_010),
                lamps: true,
                lamp_volts: true,
                ..SupplyState::default()
            },
            modules,
            searched: true,
            ..InputState::default()
        };
        for lever in &mut state.levers[..2] {
            lever.status = LeverStatus::Ok;
        }
        let mut desk = Self {
            config,
            state,
            health: Health {
                bus: Some(answering(&CHIPS)),
                levers: [moved(1); _],
                buttons: pressed(Buttons::all()),
                knobs: pressed(KnobContacts::all()),
                rounds: rounds(1000),
                port: PortRegisters {
                    status: [1, 0, 0, 0],
                    policy: 0x18,
                    request: field(300),
                    profiles: 2,
                    second: field(400),
                },
                lamp: None,
            },
            system: SystemHealth {
                rounds: rounds(500),
                free_memory: 90_000,
                memory: 425_000,
                restart: Restart::PowerOn,
            },
        };
        desk.motor(BRAKE, RUNNING);
        desk
    }

    /// The other module of the two works.
    fn motor(&mut self, module: ModuleId, view: MotorView) {
        self.state.motors = MotorViews::new(|id| {
            if id == module {
                view
            } else if id == DRIVE || id == BRAKE {
                RUNNING
            } else {
                MotorView::default()
            }
        });
    }

    fn silent(&mut self, fault: MotorFault) {
        let gone = MotorView {
            fault,
            ..MotorView::default()
        };
        self.motor(BRAKE, gone);
        self.state.levers[1].status = LeverStatus::NoSensor;
    }

    /// The first lever has the angle sensor of a button panel.
    fn magnet(&mut self) {
        self.config.levers[0] = Some(LeverConfig {
            source: Source::Angle,
            ..self.config.levers[0].unwrap()
        });
        self.state.levers[0].agc = 64;
    }

    fn look(&self) -> Diagnosis<'_> {
        Diagnosis::new(&self.config, &self.state, &self.health, &self.system)
    }
}

/// What a broken desk has to say, and nothing else.
#[track_caller]
fn fault(verdict: Verdict, name: &str, value: &str, fix: &str, damage: impl FnOnce(&mut Desk)) {
    let mut desk = Desk::new();
    damage(&mut desk);
    let found = desk.look();
    let faults = found.checks().iter();
    let faults = faults.filter(|check| matches!(check.verdict, Verdict::Bad | Verdict::Warn));
    let said: Vec<_> = faults
        .map(|check| (check.verdict, &*check.name, &*check.value, check.fix))
        .collect();
    let right = matches!(said[..], [(kind, n, v, f)] if kind == verdict && n.contains(name) && v.contains(value) && f.contains(fix));
    assert!(right, "{name}: {said:?}");
}

use Verdict::{Bad, Warn};

#[test]
fn a_good_desk_leaves_only_what_it_cannot_see() {
    let desk = Desk::new();
    let found = desk.look();
    let count = |verdict| found.count(verdict);
    // The display and the 12 V.
    let open: Vec<_> = found
        .checks()
        .iter()
        .filter(|c| c.verdict == Verdict::Try)
        .map(|c| &c.name)
        .collect();
    assert_eq!(open, ["12 V for the lamps", "Display"]);
    assert_eq!([Bad, Warn].map(count), [0, 0]);
}

#[test]
fn a_chip_that_is_silent_is_named() {
    fault(Bad, "Main board", "0x38", "U8", |d| {
        d.health.bus = Some(without(&[SUPPLY_PINS]));
    });
    fault(Bad, "Button panel", "U1, 0x20", "solder joints", |d| {
        d.health.bus = Some(without(&[CONTACTS]));
    });
    fault(Bad, "Button panel", "U3, 0x45", "solder joints", |d| {
        d.health.bus = Some(without(&[0x45]));
    });
    fault(Bad, "Button panel", "0x20, 0x44, 0x45", "cable", |d| {
        d.health.bus = Some(without(&[CONTACTS, 0x44, 0x45]));
    });
    fault(Warn, "Bus of", "0x26", "address pins", |d| {
        d.health.bus = Some(answering(&[&CHIPS[..], &[0x26]].concat()));
    });
}

/// Then every address seems to answer: only the line is named, not the chips behind it.
#[test]
fn a_line_at_0_volt_is_the_only_fault() {
    fault(Bad, "Bus of", "SDA, GP20", "BUTTON PANEL", |d| {
        d.health.bus = Some(answering(&(0..=127).collect::<Vec<_>>()));
        d.health.bus.as_mut().unwrap().hold_sda();
    });
    fault(Bad, "Bus of", "SCL, GP21", "BUTTON PANEL", |d| {
        d.health.bus.as_mut().unwrap().hold_scl();
    });
}

#[test]
fn a_motor_says_what_is_wrong_with_it() {
    for (verdict, why, fix) in [
        (Bad, MotorFault::Driver, "plug MOTOR"),
        (Bad, MotorFault::SensorBroken, "MOTOR TEMP"),
        (Bad, MotorFault::SensorShorted, "MOTOR TEMP"),
        (Bad, MotorFault::MotorHot, "cool down"),
        (Bad, MotorFault::ChipHot, "cool down"),
        (Bad, MotorFault::NoZeroMark, "one tooth"),
        (Bad, MotorFault::Refused, "number"),
        (Warn, MotorFault::Charger, "45 W"),
    ] {
        fault(verdict, "Right side, module 1", "RS-485", fix, |d| {
            let view = MotorView {
                state: MotorState::Resting,
                fault: why,
                ..RUNNING
            };
            d.motor(BRAKE, view);
        });
    }
    fault(Warn, "Left side, module 1", "RS-485", "loose", |d| {
        let view = MotorView {
            lost: 200,
            ..RUNNING
        };
        d.motor(DRIVE, view);
    });
}

/// A lost module is one fault: its lever only points to it.
#[test]
fn a_lost_module_is_one_fault() {
    fault(Bad, "Right side, module 1", "RS-485", "ribbon", |d| {
        d.silent(MotorFault::Silent);
    });
    let fix = "switch MODULE NO";
    fault(Bad, "Right side, module 1", "RS-485", fix, |d| {
        d.silent(MotorFault::Garbled);
    });
}

#[test]
fn a_supply_that_fails_is_told_from_a_weak_one() {
    // Without 20 V the modules are dead, and only the charger is to blame.
    fault(Warn, "Supply", "5.00 V", "30 W", |d| {
        d.state.supply = SupplyState {
            port: Millivolts(5000),
            ..SupplyState::default()
        };
        d.health.port.policy = 0;
        d.state.motors = MotorViews::default();
        for lever in &mut d.state.levers[..2] {
            lever.status = LeverStatus::NoPower;
        }
    });
    fault(Bad, "Supply", "23.00 V", "Unplug the desk now", |d| {
        d.state.supply.port = Millivolts(23_000);
    });
    fault(Bad, "Supply", "0.00 V", "fuse F1", |d| {
        d.health.bus = Some(without(&[PORT]));
        d.state.supply.port = Millivolts(0);
        d.health.port = PortRegisters::default();
    });
    // Only the Pico has power: the controller answers from its 3.3 V, but nothing is attached.
    fault(Bad, "Supply", "0.00 V", "Plug the charger", |d| {
        d.state.supply.port = Millivolts(0);
        d.health.port.status = [0; 4];
        d.health.port.policy = 0;
    });
    fault(Bad, "Supply", "20.01 V", "joints of U1", |d| {
        d.health.bus = Some(without(&[PORT]));
        d.health.port = PortRegisters::default();
    });
    fault(Bad, "Supply", "", "check U1", |d| {
        d.health.port.profiles = 3;
    });
    fault(Bad, "Supply", "", "R3 and R4", |d| {
        d.state.supply.port = Millivolts(100);
    });
    fault(Bad, "Supply", "9.00 V", "C15", |d| {
        d.state.supply.port = Millivolts(9000);
    });
    fault(Bad, "12 V for the lamps", "GP7", "last one", |d| {
        d.state.supply.faults.lamp_short = true;
    });
    fault(Bad, "12 V for the lamps", "GP7", "U3", |d| {
        d.state.supply.lamp_volts = false;
    });
    fault(Bad, "5 V for the Pico", "", "U2", |d| {
        d.state.supply.faults.weak_five = true;
    });
}

#[test]
fn a_magnet_is_checked_for_place_and_strength() {
    let magnet = |verdict, value, fix, damage: fn(&mut Desk)| {
        fault(verdict, "Lever 1", value, fix, |d| {
            d.magnet();
            damage(d);
        });
    };
    magnet(Bad, "0x36", "GP20", |d| {
        d.state.levers[0].status = LeverStatus::NoSensor;
    });
    magnet(Bad, "", "magnet cap", |d| {
        d.state.levers[0].status = LeverStatus::NoMagnet;
    });
    magnet(Warn, "", "distance", |d| {
        d.health.levers[0].set_magnet(MagnetStatus::TOO_STRONG);
    });
    magnet(Warn, "", "across its diameter", |d| {
        d.health.levers[0].set_magnet(MagnetStatus::TOO_WEAK);
    });
    magnet(Warn, "gain 120", "distance", |d| {
        d.state.levers[0].agc = 120;
    });
    magnet(Warn, "noise 9", "magnet cap", |d| {
        d.health.levers[0] = moved(9);
    });
    magnet(Warn, "", "loose", |d| {
        (0..200).for_each(|_| d.health.levers[0].lose());
    });
    fault(Warn, "Lever 1", "noise 12", "swings", |d| {
        d.health.levers[0] = moved(12);
    });
}

#[test]
fn contacts_and_the_controller_are_checked() {
    fault(Bad, "Doors left", "SW6, GPA2", "solder bridge", |d| {
        d.health.buttons = stuck(Buttons::DOORS_LEFT);
    });
    fault(Bad, "Menu knob, turn", "GP2", "knob board", |d| {
        d.health.knobs = pressed(KnobContacts::all() - KnobContacts::MENU_B);
    });
    fault(Warn, "Core of the controls", "701/s", "Repair", |d| {
        d.health.rounds = rounds(700);
    });
    fault(Warn, "Free memory", "39 / 415 KB", "Restart", |d| {
        d.system.free_memory = 40_000;
    });
    fault(Bad, "Last start", "", "Note", |d| {
        d.system.restart = Restart::Watchdog;
    });
}

#[test]
fn the_contacts_of_a_module_are_listed_while_it_answers() {
    let contacts = |desk: &Desk| {
        let found = desk.look();
        let all = found.checks().iter().filter(|c| c.part == Part::Buttons);
        all.filter(|c| c.name.contains("Right side, module 1"))
            .count()
    };
    let mut desk = Desk::new();
    assert_eq!(contacts(&desk), 3);
    desk.motor(BRAKE, MotorView::default());
    assert_eq!(contacts(&desk), 0);
}

#[test]
fn nothing_is_wrong_before_it_was_tried() {
    let mut desk = Desk::new();
    desk.health.buttons = PressWatch::default();
    desk.health.knobs = PressWatch::default();
    desk.health.levers = Default::default();
    let found = desk.look();
    let count = |verdict| found.count(verdict);
    // Display and 12 V, two levers, twelve buttons, two modules with three each, two knobs that turn and push.
    let open = 2 + 2 + 12 + 6 + 4;
    assert_eq!([Bad, Warn, Verdict::Try].map(count), [0, 0, open]);
}

/// Without its expander a new desk starts as a button panel. The page has to say so.
#[test]
fn a_desk_that_took_itself_for_a_panel_is_told() {
    let mut desk = Desk::new();
    desk.config = Config::default();
    desk.config.language = Language::English;
    desk.state.board.desk = false;
    desk.state.levers[..3].fill(LeverState {
        status: LeverStatus::Ok,
        ..LeverState::default()
    });
    let first = |desk: &Desk| {
        let found = desk.look();
        let said = found.checks().iter().take(2);
        said.map(|c| (c.verdict, c.name.clone(), c.fix))
            .collect::<Vec<_>>()
    };
    let small = first(&desk);
    assert_eq!(small[0].0, Verdict::Try);
    assert!(small[0].2.contains("Only for a modular desk"));
    // With a short circuit on the bus the expander is not to blame, and the power board is on that bus as well.
    desk.health.bus.as_mut().unwrap().hold_sda();
    let shorted = first(&desk);
    assert!(shorted[0].2.contains("line at 0 V first"));
    assert!(shorted[1].1.contains("Bus of") && shorted[1].2.contains("BUTTON PANEL off"));
}

/// The pins on the page are those of the pin table.
#[test]
fn a_button_of_the_panel_is_named_with_its_pin() {
    for (pin, button) in PANEL_CONTACTS.into_iter().enumerate() {
        let port = if pin < 8 { "GPA" } else { "GPB" };
        let pin = format!(", {port}{}", pin % 8);
        let mut named = PANEL.iter().filter(|part| part.button == button);
        assert!(named.all(|part| part.place.ends_with(&pin)), "{pin}");
    }
}
