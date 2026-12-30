//! Tells the builder of a desk which part is wrong and what to do.

use crate::buttons::{Buttons, ModuleContacts, module_buttons};
use crate::chips::{CONTACTS, PORT, SUPPLY_PINS};
use crate::config::{Config, Layout, UsedLever};
use crate::hardware::panel;
use crate::health::{
    BusScan, Health, KnobContacts, LoopWatch, MagnetStatus, Restart, SystemHealth,
};
use crate::lever::Source;
use crate::module::{ModuleId, ModuleSet, Place, Side};
use crate::motor::{MotorFault, MotorState};
use crate::state::{InputState, LeverStatus};
use crate::supply::{VBUS_MAX, VBUS_MIN};
use crate::texts::translate;
use crate::time::{Duration, seconds};
use crate::units::Millivolts;
use alloc::borrow::ToOwned as _;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use bitflags::Flags;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Measured and good.
    Ok,
    /// The builder has to do or look at something.
    Try,
    /// Works, but not as it should.
    Warn,
    Bad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Boards,
    Power,
    Levers,
    Buttons,
    Screen,
    Controller,
}

impl Part {
    pub const ALL: [Self; 6] = [
        Self::Boards,
        Self::Power,
        Self::Levers,
        Self::Buttons,
        Self::Screen,
        Self::Controller,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Boards => "Boards",
            Self::Power => "Power",
            Self::Levers => "Levers",
            Self::Buttons => "Buttons and lamps",
            Self::Screen => "Screen",
            Self::Controller => "Controller",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub part: Part,
    pub verdict: Verdict,
    pub name: String,
    /// What was measured, or where the part is.
    pub value: String,
    pub text: &'static str,
    pub fix: &'static str,
    /// The button with a lamp to light.
    pub lamp: Option<Buttons>,
}

/// Limits without a data sheet behind them, see docs/7-software.mdx. Set them from the first real desk.
mod limits {
    use super::{Duration, seconds};

    /// The AS5600 has 0 to 128 at 3.3 V, the middle is best.
    pub const GAIN: core::ops::RangeInclusive<u8> = 16..=112;
    /// Raw steps between the highest and the lowest reading of a second.
    pub const NOISE_ANGLE: i32 = 3;
    pub const NOISE_MODULE: i32 = 10;
    pub const NOISE_POT: i32 = 64;
    /// One failed reading in so many.
    pub const LOST: u32 = 1000;
    /// Rounds of the controls in a second, 1000 are wanted.
    pub const RATE: u32 = 950;
    /// Longest round of the network and the screen.
    pub const PAUSE: Duration = seconds(1);
    /// The settings page alone needs about 50 KB while it is made.
    pub const MEMORY: usize = 64 * 1024;
}

/// A button of the control panel, and its place on the board and its pin.
struct PanelButton {
    button: Buttons,
    name: &'static str,
    place: &'static str,
}

const fn on_panel(button: Buttons, name: &'static str, place: &'static str) -> PanelButton {
    PanelButton {
        button,
        name,
        place,
    }
}

const PANEL: [PanelButton; 12] = [
    on_panel(Buttons::ACKNOWLEDGE, "SHP and CA", "SW1, GPA1"),
    on_panel(Buttons::HORN_1, "Horn 1", "SW2, GPA0"),
    on_panel(Buttons::HORN_2, "Horn 2", "SW3, GPB6"),
    on_panel(Buttons::SANDING, "Sand", "SW4, GPB5"),
    on_panel(Buttons::ETCS, "ETCS", "SW5, GPA3"),
    on_panel(Buttons::DOORS_LEFT, "Doors left", "SW6, GPA2"),
    on_panel(Buttons::DOORS_CLOSE, "Close doors", "SW7, GPB4"),
    on_panel(Buttons::DOORS_RIGHT, "Doors right", "SW8, GPB3"),
    on_panel(Buttons::SPRING_BRAKE, "Spring brake", "SW9, GPA5"),
    on_panel(Buttons::RELEASE_BRAKE, "Release the brake", "SW10, GPA6"),
    on_panel(Buttons::CRUISE, "Cruise control", "SW11, GPB0"),
    on_panel(Buttons::SHUNTING, "Shunting mode", "SW12, GPB1"),
];

/// What a check found.
#[derive(Debug, Clone, Copy)]
struct Finding {
    verdict: Verdict,
    text: &'static str,
    fix: &'static str,
}

const fn finding(verdict: Verdict, text: &'static str, fix: &'static str) -> Finding {
    Finding { verdict, text, fix }
}

const fn ok(text: &'static str) -> Finding {
    finding(Verdict::Ok, text, "")
}

const fn bad(text: &'static str, fix: &'static str) -> Finding {
    finding(Verdict::Bad, text, fix)
}

const fn warn(text: &'static str, fix: &'static str) -> Finding {
    finding(Verdict::Warn, text, fix)
}

const fn open(text: &'static str, fix: &'static str) -> Finding {
    finding(Verdict::Try, text, fix)
}

fn list<const N: usize>(parts: [Option<String>; N]) -> String {
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    parts.join(", ")
}

/// 9020 as "9.02".
fn thousandths(value: i32) -> String {
    format!("{}.{:02}", value / 1000, value % 1000 / 10)
}

pub struct Diagnosis<'a> {
    config: &'a Config,
    state: &'a InputState,
    health: &'a Health,
    system: &'a SystemHealth,
    checks: Vec<Check>,
}

impl<'a> Diagnosis<'a> {
    pub fn new(
        config: &'a Config,
        state: &'a InputState,
        health: &'a Health,
        system: &'a SystemHealth,
    ) -> Self {
        let mut this = Self {
            config,
            state,
            health,
            system,
            checks: Vec::with_capacity(48),
        };
        if this.desk() {
            this.boards();
            this.power();
        } else {
            this.panel();
        }
        for used in config.used() {
            this.lever(&used);
        }
        if this.desk() {
            this.desk_buttons();
            this.screen();
        } else {
            this.panel_buttons();
        }
        this.controller();
        this
    }

    pub fn checks(&self) -> &[Check] {
        &self.checks
    }

    pub fn count(&self, verdict: Verdict) -> usize {
        let same = self.checks.iter().filter(|check| check.verdict == verdict);
        same.count()
    }

    fn desk(&self) -> bool {
        self.config.layout == Layout::Platform
    }

    fn t(&self, english: &'static str) -> &'static str {
        translate(english, self.config.language)
    }

    fn add(&mut self, part: Part, name: String, value: String, found: Finding) {
        self.checks.push(Check {
            part,
            verdict: found.verdict,
            name,
            value,
            text: self.t(found.text),
            fix: self.t(found.fix),
            lamp: None,
        });
    }

    /// A part whose name has a translation, at a fixed place.
    fn say(&mut self, part: Part, name: &'static str, value: &str, found: Finding) {
        self.add(part, self.t(name).to_owned(), value.to_owned(), found);
    }

    fn module_name(&self, id: ModuleId) -> String {
        let side = match id.side {
            Side::Left => "Left side, module",
            Side::Right => "Right side, module",
        };
        let number = match id.place {
            Place::First => 1,
            Place::Second => 2,
        };
        format!("{} {number}", self.t(side))
    }

    fn present(&self, id: ModuleId) -> bool {
        self.state.motors.of(id).state != MotorState::Absent
    }

    /// Modules the settings use.
    fn wanted(&self) -> ModuleSet {
        let levers = self
            .config
            .used()
            .filter_map(|used| used.lever.source.module());
        levers
            .chain(self.config.direction)
            .map(ModuleSet::from)
            .collect()
    }

    /// Reports when the chips on the bus cannot be checked, because a line stays low.
    fn line_is_low(&mut self, bus: &BusScan, fix: &'static str) -> bool {
        if bus.held() {
            let line = if bus.sda_low() {
                "SDA, GP20 = 0 V"
            } else {
                "SCL, GP21 = 0 V"
            };
            let text = "This line does not leave 0 V, so no chip on it can answer.";
            self.say(
                Part::Boards,
                "Bus of the control module",
                line,
                bad(text, fix),
            );
        }
        bus.held()
    }

    fn boards(&mut self) {
        let Some(bus) = self.health.bus else {
            let looking = open("Looking for the boards.", "");
            return self.say(Part::Boards, "Boards", "", looking);
        };
        let fix = "Unplug the desk, take the cable BUTTON PANEL off the main board and start again. If it works now, the short circuit is in that cable or on the panel, if not, on the main board.";
        if !self.line_is_low(&bus, fix) {
            self.chips(&bus);
        }
        self.modules();
    }

    fn chips(&mut self, bus: &BusScan) {
        struct PanelChip {
            address: u8,
            place: &'static str,
            text: &'static str,
        }
        const PANEL_CHIPS: [PanelChip; 3] = [
            PanelChip {
                address: CONTACTS,
                place: "U1, 0x20",
                text: "The chip that reads the twelve buttons does not answer.",
            },
            PanelChip {
                address: 0x44,
                place: "U2, 0x44",
                text: "The chip for the lamps of the left half does not answer.",
            },
            PanelChip {
                address: 0x45,
                place: "U3, 0x45",
                text: "The chip for the lamps of the right half does not answer.",
            },
        ];
        /// The chips above, and the addresses that all TLC59108F chips listen to: for all of them until they are
        /// set up, and for a reset.
        const KNOWN: [u8; 7] = [CONTACTS, PORT, SUPPLY_PINS, 0x44, 0x45, 0x48, 0x4B];
        if PANEL_CHIPS.iter().all(|chip| !bus.has(chip.address)) {
            let fix = "Check the cable between BUTTON PANEL of the main board and the panel. Its green lamp D11 shows whether it has 3.3 V.";
            let dead = bad("None of its three chips answers.", fix);
            self.say(Part::Boards, "Button panel", "0x20, 0x44, 0x45", dead);
        } else {
            for PanelChip {
                address,
                place,
                text,
            } in PANEL_CHIPS
            {
                let fix = "Check the solder joints of this chip on the panel.";
                let found = if bus.has(address) {
                    ok("Answers.")
                } else {
                    bad(text, fix)
                };
                self.say(Part::Boards, "Button panel", place, found);
            }
        }
        let found = if bus.has(SUPPLY_PINS) {
            ok("Answers.")
        } else {
            bad(
                "The chip that reports the state of the supply does not answer.",
                "Check the solder joints of U8 on the main board.",
            )
        };
        self.say(Part::Boards, "Main board", "U8, 0x38", found);
        let all = BusScan::FIRST..=BusScan::LAST;
        for chip in all.filter(|chip| bus.has(*chip) && !KNOWN.contains(chip)) {
            let stranger = warn(
                "No chip of the desk has this address.",
                "Look for a solder bridge or a cold joint at the address pins of the chips on the button panel.",
            );
            let address = format!("0x{chip:02X}");
            self.say(
                Part::Boards,
                "Bus of the control module",
                &address,
                stranger,
            );
        }
    }

    fn modules(&mut self) {
        // Without 20 V they are dead, and that is said below.
        if !self.state.supply.lamps {
            return;
        }
        if !self.state.searched {
            let looking = open("Looking for the lever modules.", "");
            return self.say(Part::Boards, "Lever modules", "", looking);
        }
        let expected = self.wanted() | self.state.modules;
        if expected.is_empty() {
            let none = warn("No lever module answers.", MotorFault::Silent.text().fix);
            return self.say(Part::Boards, "Lever modules", "", none);
        }
        for id in expected.modules() {
            let view = self.state.motors.of(id);
            let heat = view
                .temperature
                .map(|heat| format!("{} °C", heat.celsius()));
            let refused = view.refused.map(|setting| format!("{setting}"));
            let value = list([Some("RS-485".to_owned()), heat, refused]);
            let found = self.module(id);
            self.add(Part::Boards, self.module_name(id), value, found);
        }
    }

    fn module(&self, id: ModuleId) -> Finding {
        let view = self.state.motors.of(id);
        let told = |verdict, fault: MotorFault| {
            let text = fault.text();
            finding(verdict, text.text, text.fix)
        };
        if !self.present(id) {
            let garbled = view.fault == MotorFault::Garbled;
            let fault = if garbled {
                view.fault
            } else {
                MotorFault::Silent
            };
            return told(Verdict::Bad, fault);
        }
        match view.fault {
            MotorFault::Held | MotorFault::Range => told(Verdict::Try, view.fault),
            MotorFault::Charger | MotorFault::Restarted => told(Verdict::Warn, view.fault),
            MotorFault::None if view.lost > 10 && view.lost > view.reads / limits::LOST => warn(
                "Some answers of this module are lost.",
                "Check the plugs of the ribbon: a contact is loose.",
            ),
            MotorFault::None if view.state == MotorState::Running => told(Verdict::Ok, view.fault),
            MotorFault::None if view.state == MotorState::Resting => open(
                "Answers, but no lever uses it. Choose it on the page Levers.",
                "",
            ),
            MotorFault::None => open("Its lever looks for its zero.", ""),
            MotorFault::Silent
            | MotorFault::Garbled
            | MotorFault::Refused
            | MotorFault::Driver
            | MotorFault::MotorHot
            | MotorFault::ChipHot
            | MotorFault::SensorBroken
            | MotorFault::SensorShorted
            | MotorFault::NoZeroMark
            | MotorFault::WrongWay => told(Verdict::Bad, view.fault),
        }
    }

    fn power(&mut self) {
        let Some(bus) = self.health.bus.filter(|bus| !bus.held()) else {
            return;
        };
        let supply = self.state.supply;
        let current = self.health.port.current();
        let volt = format!("{} V", thousandths(supply.port.0));
        let ampere = (current.0 > 0).then(|| format!("{} A", thousandths(current.0)));
        let value = list([Some(volt), ampere]);
        if let Some(broken) = self.broken_port(&bus) {
            return self.say(Part::Power, "Supply", &value, broken);
        }
        let found = if self.health.port.full_power(supply.port) {
            ok("Enough for lamps and motors.")
        } else {
            warn(
                "Lamps, motors and the buttons of the lever modules stay off with this charger.",
                "Use a USB-C charger with 20 V and 1.5 A (30 W or more) and a cable with USB-C at both ends, in the socket POWER.",
            )
        };
        self.say(Part::Power, "Supply", &value, found);
        if supply.faults.weak_five {
            let weak = bad(
                "The converter for the 5 V does not hold its voltage. The Pico can stop at any moment.",
                "Do not drive with it. Unplug the ribbons and the button panel one after another. If it stays, check U2 on the main board.",
            );
            self.say(Part::Power, "5 V for the Pico", "", weak);
        }
        let lamps = if supply.faults.lamp_short {
            bad(
                "Shorted or overloaded: the switch U4 limits the current.",
                "Unplug the ribbons and the button panel one after another. The last one has the short circuit. With none left check the main board.",
            )
        } else if !supply.lamps {
            return;
        } else if supply.lamp_volts {
            open(
                "Switched on. The desk cannot measure it behind the switch, so light a lamp below.",
                "All dark: measure pin 3 of BUS LEFT on the main board. Without 12 V check U4 there.",
            )
        } else {
            bad(
                "The converter for the 12 V does not run.",
                "Check U3 on the main board. Its green lamp 12V shows the same.",
            )
        };
        self.say(Part::Power, "12 V for the lamps", "GP7", lamps);
    }

    /// What keeps the charger from working at all.
    fn broken_port(&self, bus: &BusScan) -> Option<Finding> {
        const NONE: Millivolts = Millivolts(1000);
        const FIVE: core::ops::RangeInclusive<Millivolts> = Millivolts(4000)..=Millivolts(5700);
        let vbus = self.state.supply.port;
        let port = &self.health.port;
        Some(if vbus > VBUS_MAX {
            bad(
                "The voltage is higher than 20 V.",
                "Unplug the desk now and try another charger. If this stays, check R3 and R4 on the main board.",
            )
        } else if vbus < NONE && !port.attached() {
            // The 3.3 V of the Pico feeds the controller as well, so it answers without a charger. But then nothing is attached.
            bad(
                "It has no voltage.",
                "Plug the charger into the socket POWER, not into the Pico. Then check the fuse F1 on the main board.",
            )
        } else if !bus.has(PORT) {
            bad(
                "It has voltage, but its USB-C controller does not answer.",
                "Check the solder joints of U1 on the main board.",
            )
        } else if !port.is_set_up() {
            bad(
                "The memory of its USB-C controller is not written, so it does not ask for 20 V.",
                "Unplug the USB-C cable and plug it in again. If this stays, check U1 on the main board.",
            )
        } else if vbus < NONE {
            bad(
                "Its USB-C controller works, but the voltage does not reach the Pico.",
                "Check R3 and R4 on the main board.",
            )
        } else if vbus < VBUS_MIN && !FIVE.contains(&vbus) {
            bad(
                "This is neither 5 V nor 20 V.",
                "Measure the voltage at C15 of the main board. If it is right there, check R3 and R4. If not, try another charger.",
            )
        } else {
            return None;
        })
    }

    fn panel(&mut self) {
        let bus = self.health.bus;
        let fix = if bus.is_some_and(|bus| bus.held()) {
            "Only for a modular desk: repair the line at 0 V first, then restart."
        } else {
            "Only for a modular desk: check the solder joints of U1, U8, R21 and R22 on the main board, then restart."
        };
        let text = "The controller works as a button panel. That is wrong in a modular desk: its main board did not answer at the start.";
        self.say(Part::Boards, "Main board", "0x28, 0x38", open(text, fix));
        let fix = "Button panel: check the wires of the sensor and of the button module. Modular desk: unplug it and take the cable BUTTON PANEL off the main board. If it works now, the short circuit is in that cable or on the panel, if not, on the main board.";
        let low = bus.is_none_or(|bus| self.line_is_low(&bus, fix));
        if !low && self.state.board.expander {
            self.say(Part::Boards, "Button module", "0x20", ok("Answers."));
        }
    }

    fn lever(&mut self, used: &UsedLever<'_>) {
        let source = used.lever.source;
        let now = self.state.levers.get(used.number).copied();
        let status = now.map_or(LeverStatus::Off, |lever| lever.status);
        let place = source
            .module()
            .map_or_else(|| "0x36".to_owned(), |id| self.module_name(id));
        let (value, found) = match status {
            LeverStatus::NoPower => (
                place,
                open(
                    "Its module needs a charger with 20 V. Repair the supply first.",
                    "",
                ),
            ),
            LeverStatus::NoSensor if source.is_module() => (
                place,
                open("Its module does not give an angle. Repair that first.", ""),
            ),
            LeverStatus::Searching => (
                place,
                open(
                    "It looks for its zero. Keep your hands off it for some seconds.",
                    "",
                ),
            ),
            LeverStatus::NoSensor => (
                place,
                bad(
                    "The angle sensor does not answer.",
                    "Check the wires of the sensor: 3.3 V, GND, SDA on GP20, SCL on GP21.",
                ),
            ),
            LeverStatus::NoMagnet => (
                String::new(),
                bad(
                    "The sensor works, but it sees no magnet.",
                    "Push the magnet cap onto the axle up to its stop and tighten its screw. Look whether the magnet is in it.",
                ),
            ),
            LeverStatus::Off | LeverStatus::Ok | LeverStatus::NotCalibrated => {
                (self.reading(used), self.sensor(used))
            }
        };
        let name = self.config.lever_name(used.number);
        self.add(Part::Levers, name, value, found);
    }

    fn reading(&self, used: &UsedLever<'_>) -> String {
        let source = used.lever.source;
        let watch = self.health.levers.get(used.number).copied();
        let watch = watch.unwrap_or_default();
        let gain = self
            .state
            .levers
            .get(used.number)
            .map_or(0, |lever| lever.agc);
        let angle = source == Source::Angle;
        let gain = angle.then(|| format!("{} {gain}", self.t("magnet gain")));
        let noise = watch
            .quiet()
            .map_or_else(|| "–".to_owned(), |noise| format!("{noise}"));
        let travel = watch.travel();
        let travel = if source.is_pot() {
            format!("{} %", travel * 100 / source.range())
        } else {
            format!("{}°", travel * 360 / source.range())
        };
        let noise = format!("{} {noise}", self.t("noise"));
        let travel = format!("{} {travel}", self.t("travel"));
        list([gain, Some(noise), Some(travel)])
    }

    fn sensor(&self, used: &UsedLever<'_>) -> Finding {
        const DISTANCE: &str =
            "Check the distance between the magnet and the sensor: the best gain is about 64.";
        let source = used.lever.source;
        let watch = self.health.levers.get(used.number).copied();
        let watch = watch.unwrap_or_default();
        let angle = source == Source::Angle;
        let gain = self
            .state
            .levers
            .get(used.number)
            .map_or(0, |lever| lever.agc);
        let (noise, restless) = match source {
            Source::Angle => (
                limits::NOISE_ANGLE,
                "If this stays, tighten the screw of the magnet cap.",
            ),
            Source::Module(_) => (
                limits::NOISE_MODULE,
                "If this stays, the motor swings: choose no force for this lever and look whether it ends.",
            ),
            Source::PotGp26 | Source::PotGp27 | Source::PotGp28 => (
                limits::NOISE_POT,
                "If this stays, check the three wires of the potentiometer.",
            ),
        };
        if angle && watch.magnet().contains(MagnetStatus::TOO_STRONG) {
            warn("The magnet is too strong or too close.", DISTANCE)
        } else if angle && watch.magnet().contains(MagnetStatus::TOO_WEAK) {
            warn(
                "The magnet is too weak or too far away.",
                "Push the magnet cap onto the axle up to its stop and tighten its screw. The magnet has to be magnetised across its diameter.",
            )
        } else if watch.loses(limits::LOST) {
            warn(
                "Some readings fail.",
                "Check the plugs of the sensor cable: a contact is loose.",
            )
        } else if watch.quiet().is_some_and(|quiet| quiet > noise) {
            warn(
                "The reading is restless. Let the lever rest for some seconds.",
                restless,
            )
        } else if angle && !limits::GAIN.contains(&gain) {
            warn("The magnet gain is close to its limit.", DISTANCE)
        } else if watch.travel() < source.range() / 20 {
            let fix = if source.is_module() {
                "If nothing changes, the belt does not turn with the lever, or the plug ENCODER is loose."
            } else {
                "If nothing changes, the magnet does not turn with the axle, or the wiper of the potentiometer is not connected."
            };
            open("Move this lever from end to end.", fix)
        } else if used.lever.calibrated() {
            ok("Works.")
        } else {
            open("Works. Store its range on the page Levers.", "")
        }
    }

    fn button(&mut self, name: String, place: &str, button: Buttons, lamp: bool) {
        let watch = &self.health.buttons;
        let found = contact(watch.stuck(), watch.worked(), button, "Press it.");
        self.add(Part::Buttons, name, place.to_owned(), found);
        if let Some(check) = self.checks.last_mut() {
            check.lamp = lamp.then_some(button);
        }
    }

    fn panel_buttons(&mut self) {
        for (number, pin) in panel::BUTTONS.iter().enumerate() {
            let name = format!("{} {number}", self.t("Button"));
            let button = Buttons::from_bits_retain(1 << number);
            self.button(name, &format!("GP{}", pin.0), button, false);
        }
        let inputs = if self.state.board.expander {
            16..30
        } else {
            0..0
        };
        for number in inputs {
            let pin = if number < 23 {
                format!("GPA{}", number - 16)
            } else {
                format!("GPB{}", number - 23)
            };
            let name = format!("{} {number}", self.t("Button"));
            self.button(name, &pin, Buttons::from_bits_retain(1 << number), false);
        }
    }

    fn desk_buttons(&mut self) {
        for on_panel in PANEL {
            let name = self.t(on_panel.name).to_owned();
            self.button(name, on_panel.place, on_panel.button, true);
        }
        let direction = self.config.direction;
        for id in ModuleId::ALL {
            if !self.present(id) {
                continue;
            }
            for (contact, switch, name) in [
                (ModuleContacts::FIRST, "SW3", "Direction forward"),
                (ModuleContacts::SECOND, "SW2", "Direction neutral"),
                (ModuleContacts::THIRD, "SW1", "Direction reverse"),
            ] {
                let name = if direction == Some(id) {
                    self.t(name).to_owned()
                } else {
                    self.module_name(id)
                };
                self.button(name, switch, module_buttons(contact, id, direction), true);
            }
        }
        let menu = KnobContacts::MENU_A | KnobContacts::MENU_B;
        let light = KnobContacts::LIGHT_A | KnobContacts::LIGHT_B;
        for (name, place, contacts, action) in [
            ("Menu knob, turn", "GP2, GP1", menu, "Turn it."),
            (
                "Menu knob, push",
                "GP11",
                KnobContacts::MENU_PUSH,
                "Press it.",
            ),
            ("Headlight knob, turn", "GP9, GP8", light, "Turn it."),
            (
                "Headlight knob, push",
                "GP6",
                KnobContacts::LIGHT_PUSH,
                "Press it.",
            ),
        ] {
            let watch = &self.health.knobs;
            let found = contact(watch.stuck(), watch.worked(), contacts, action);
            self.say(Part::Buttons, name, place, found);
        }
    }

    fn screen(&mut self) {
        let look = open(
            "The desk cannot see its own display. Show the test picture and compare.",
            "Good: a thin amber line along all four edges, then red, green, blue and white from the left, an even grey ramp, and no coloured dots in the fine patterns. Dark: contacts 1, 2 and 9 of the wide ribbon, or the display cable. Light without a picture: contacts 3 to 8.",
        );
        self.say(Part::Screen, "Display", "480 × 320", look);
    }

    fn controller(&mut self) {
        if let Some(rounds) = self.health.rounds.last() {
            let value = pace(&self.health.rounds, 1, "µs");
            let found = if rounds.rate < limits::RATE {
                warn(
                    "The controls are read too slowly.",
                    "Usually a chip does not answer in time. Repair the boards first.",
                )
            } else {
                ok("Fast enough.")
            };
            self.say(Part::Controller, "Core of the controls", &value, found);
        }
        if let Some(rounds) = self.system.rounds.last() {
            let value = pace(&self.system.rounds, 1000, "ms");
            let found = if rounds.longest > limits::PAUSE {
                warn(
                    "It stops for more than a second.",
                    "Close other browser windows with this page. If it stays, try without Wi-Fi.",
                )
            } else {
                ok("Fast enough.")
            };
            let name = "Core of the screen and the network";
            self.say(Part::Controller, name, &value, found);
        }
        let system = self.system;
        let memory = format!(
            "{} / {} KB",
            system.free_memory / 1024,
            system.memory / 1024
        );
        let found = if system.free_memory < limits::MEMORY {
            warn(
                "Little memory is left, the settings page may stay empty.",
                "Restart the desk and look at this number again. If it falls with time, that is a fault of the firmware.",
            )
        } else {
            ok("Enough.")
        };
        self.say(Part::Controller, "Free memory", &memory, found);
        self.say(
            Part::Controller,
            "Last start",
            "",
            last_start(system.restart),
        );
    }
}

fn contact<C: Flags + Copy>(stuck: C, worked: C, wanted: C, action: &'static str) -> Finding {
    if stuck.intersects(wanted) {
        bad(
            "Closed all the time.",
            "Look for a solder bridge at the part and at its plug, and for a wire to GND.",
        )
    } else if worked.contains(wanted) {
        ok("Works.")
    } else if worked.intersects(wanted) {
        bad(
            "Only one of its two contacts works.",
            "Check the solder joints of the knob and the wide ribbon between the main board and the knob board.",
        )
    } else {
        open(action, "")
    }
}

/// Rounds in a second and how long they take, in `parts` of a microsecond.
fn pace(watch: &LoopWatch, parts: u64, unit: &str) -> String {
    let Some(rounds) = watch.last() else {
        return String::new();
    };
    let [average, longest, worst] =
        [rounds.average, rounds.longest, watch.worst()].map(|time| time.as_ticks() / parts);
    format!(
        "{}/s, {average}–{longest} {unit}, max {worst} {unit}",
        rounds.rate
    )
}

const fn last_start(why: Restart) -> Finding {
    match why {
        Restart::Unknown => open("The Pico does not know why.", ""),
        Restart::PowerOn => ok("The power was switched on."),
        Restart::RunPin => ok("The RUN pin was pulled low."),
        Restart::Software => ok("The settings or an update asked for it."),
        Restart::Watchdog => bad(
            "The firmware hung for 15 seconds.",
            "Note what you did before it. If it comes back, unplug one board after another until it stays away.",
        ),
        Restart::Debugger => ok("A debugger asked for it."),
        Restart::Glitch => bad(
            "A spike on the 3.3 V supply.",
            "Look for a loose plug and a short circuit on the 3.3 V wires.",
        ),
        Restart::Brownout => bad(
            "The supply voltage broke down.",
            "Watch the green lamp 5V of the main board while the lamps are lit. Then try another cable and charger.",
        ),
    }
}

#[cfg(test)]
mod tests;
