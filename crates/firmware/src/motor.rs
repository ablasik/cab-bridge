//! What the Pico asks the motor chip of one lever module for, from its reset to the force of the lever.

use crate::buttons::ModuleContacts;
use crate::cogging::Cogging;
use crate::curve::ForceCurve;
use crate::feels::Feel;
use crate::haptic::{
    ChipPosition, Haptic, POWER_MAX, Sample, Supply, Temperature, UNITS_PER_DEGREE, UNITS_PER_RAD,
};
use crate::lever::{Ends, Haptics, LeverKind};
use crate::time::{Duration, Instant, micros, millis, seconds, since};
use crate::tmc::{
    self, Address, BootCommand, ErrorFlags, Operation, Parameter as P, Reply, StatusFlags, Subject,
};
use crate::units::{NewtonMetres, Radians, Watts};
use crate::{low16, whole};
use bitflags::bitflags;

mod rows;
use rows::{ARM, BAUD_ROW, BOOT, CLEAR, CLOCK_ROW, GO, SETTINGS, STRONG};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MotorState {
    #[default]
    Absent,
    Starting,
    Searching,
    Running,
    Resting,
}

/// Why a lever has no force, or no angle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MotorFault {
    #[default]
    None,
    Silent,
    Garbled,
    Refused,
    Driver,
    MotorHot,
    ChipHot,
    SensorBroken,
    SensorShorted,
    NoZeroMark,
    Held,
    WrongWay,
    Range,
    Restarted,
    Charger,
}

impl MotorFault {
    pub const ALL: [Self; 15] = [
        Self::None,
        Self::Silent,
        Self::Garbled,
        Self::Refused,
        Self::Driver,
        Self::MotorHot,
        Self::ChipHot,
        Self::SensorBroken,
        Self::SensorShorted,
        Self::NoZeroMark,
        Self::Held,
        Self::WrongWay,
        Self::Range,
        Self::Restarted,
        Self::Charger,
    ];
}

bitflags! {
    /// What a module lights: its lamps, and the glow of all three.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct Outputs: u8 {
        const LAMP_1 = 1 << 0;
        const LAMP_2 = 1 << 1;
        const LAMP_3 = 1 << 2;
        const GLOW = 1 << 3;
    }
}

impl Outputs {
    pub const fn new(lamps: ModuleContacts, glow: bool) -> Self {
        let lamps = Self::from_bits_retain(lamps.bits());
        if glow { lamps.union(Self::GLOW) } else { lamps }
    }

    /// GPIO pin of the chip for this output.
    const fn pin(self) -> u8 {
        match self {
            Self::LAMP_1 => 2,
            Self::LAMP_2 => 3,
            Self::LAMP_3 => 4,
            _ => 9,
        }
    }
}

/// A curve with a number that no other one had since the start.
#[derive(Debug, Clone, Copy)]
pub struct ActiveCurve {
    pub id: u32,
    pub curve: ForceCurve,
}

/// What the rest of the firmware wants from a module.
#[derive(Debug, Clone, Copy)]
pub struct MotorOrders {
    /// The curve of the haptics editor, used instead of the table of the feel.
    pub curve: Option<ActiveCurve>,
    /// A lever in the settings uses this module.
    pub wanted: bool,
    /// The charger is strong enough for this motor too.
    pub power: bool,
    /// What the supply has for this motor.
    pub budget: Watts,
    pub haptics: Haptics,
    /// The stored ends, once calibrated.
    pub ends: Option<Ends>,
    pub outputs: Outputs,
}

impl Default for MotorOrders {
    fn default() -> Self {
        Self {
            curve: None,
            wanted: false,
            power: true,
            budget: POWER_MAX,
            haptics: Haptics::default(),
            ends: None,
            outputs: Outputs::empty(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MotorView {
    pub state: MotorState,
    pub fault: MotorFault,
    /// Number of the setting the chip refused, or its folded `GDRV_ERROR_FLAGS`.
    pub refused: Option<u16>,
    pub temperature: Option<Temperature>,
    pub reads: u32,
    pub lost: u32,
}

/// One question on the bus and how long to wait for its answer. An answer is as long as its question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Talk {
    bytes: tmc::Frame,
    length: usize,
    fast: bool,
}

impl Talk {
    pub const WAIT: Duration = millis(3);

    pub fn bytes(&self) -> &[u8] {
        self.bytes.get(..self.length).unwrap_or_default()
    }

    /// 1 Mbit/s, or 115200 bit/s for a chip that has no crystal clock yet.
    pub const fn fast(&self) -> bool {
        self.fast
    }
}

/// In the order of a start. Up to Go the bootloader answers; from Contact on, the chip answers in parameter mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum Stage {
    #[default]
    Gone,
    Probe,
    Name,
    Boot,
    Ready,
    Go,
    Contact,
    Set,
    Clear,
    Sensor,
    Align,
    Aligned,
    Arm,
    SearchRead,
    SearchWrite,
    Strong,
    Read,
    Write,
    Errors,
    Off,
    Rest,
}

/// Slow and weak towards the zero mark.
#[derive(Debug, Clone, Copy)]
struct Search {
    from: i32,
    seen: i32,
    mark: i32,
    home: i32,
    low: i32,
    high: i32,
    place: i32,
    way: i32,
    marked: Instant,
    turned: bool,
    /// The mark was found, and the lever goes back to where it stood.
    returning: bool,
    progress: Progress,
}

#[derive(Debug, Clone, Copy, Default)]
struct Progress {
    zeroed: bool,
    /// The encoder has moved.
    counts: bool,
    /// The lever has gone where its motor pushed.
    obeyed: bool,
}

impl Search {
    const fn new(now: Instant) -> Self {
        Self {
            from: FAR,
            seen: FAR,
            mark: FAR,
            home: 0,
            low: FAR,
            high: FAR,
            place: FAR,
            way: 1,
            marked: now,
            turned: false,
            returning: false,
            progress: Progress {
                zeroed: false,
                counts: false,
                obeyed: false,
            },
        }
    }

    const fn mark(&mut self, at: i32, now: Instant) {
        self.mark = at;
        self.marked = now;
    }

    /// Back to where the lever stood, so that the driver finds it as it was left.
    const fn turn_back(&mut self, at: i32, now: Instant) {
        self.returning = true;
        self.way = if self.home < at { -1 } else { 1 };
        self.place = at;
        self.mark(at, now);
    }
}

/// What is asked between two rounds of the lever.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Aside {
    Contact(ModuleContacts),
    Temperature,
    Errors,
    Output { output: Outputs, on: bool },
}

/// The three contacts, then in turn the temperature or the errors.
#[derive(Debug, Clone, Copy)]
struct Turn(u8);

impl Turn {
    const fn question(self) -> Aside {
        match (self.0 % 4, self.0 < 4) {
            (0, _) => Aside::Contact(ModuleContacts::FIRST),
            (1, _) => Aside::Contact(ModuleContacts::SECOND),
            (2, _) => Aside::Contact(ModuleContacts::THIRD),
            (_, true) => Aside::Temperature,
            (_, false) => Aside::Errors,
        }
    }
}

/// The motor stays off although the angle is good, or gets no more tries.
#[derive(Debug, Clone, Copy, Default)]
struct Blocked {
    limp: bool,
    latched: bool,
}

/// No answer for this long: by then the chip has stopped its motor, see `HEARTBEAT_MS`.
const LOST: Duration = millis(25);
/// A chip that answers has its clock and its converter ready long before that.
const READY_MOST: Duration = millis(300);
const HEARTBEAT_MS: i32 = 25;
/// `ABN_1_INIT_DELAY`, PM p. 48: no alignment takes less.
const ALIGN_LEAST: Duration = seconds(1);
const ALIGN_MOST: Duration = seconds(8);
/// `ACTUAL_POSITION` until the zero mark sets it to 0.
const FAR: i32 = 1 << 30;
const TRY_AGAIN: Duration = seconds(10);
const BLOCKED: Duration = millis(500);
/// Before and after an answer, so that the driver of the Pico has let go of the bus. The data sheet names no unit.
const PAUSE: u8 = 4;
/// Steps in a microsecond, 20 degrees in a second.
const SEARCH_SPEED: f32 = 20.0 * UNITS_PER_DEGREE / 1e6;
const LEAD: i32 = whole(1.5 * UNITS_PER_DEGREE);
const DEGREE: i32 = whole(UNITS_PER_DEGREE);
const SENSOR_READS: usize = 8;
/// From a sample to the new target in the chip.
const LATE: Duration = micros(400);
const START: Instant = Instant::from_ticks(0);

/// A target for the chip, made with these ends and this curve.
#[derive(Debug, Clone, Copy, Default)]
struct Drive {
    target: ChipPosition,
    forced: bool,
    middle: ChipPosition,
    curve: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct LeverModule {
    address: Address,
    orders: MotorOrders,
    view: MotorView,
    /// Contacts, bit 0 is GPIO10.
    pressed: ModuleContacts,
    /// The place of the lever, once its zero is known.
    position: Option<ChipPosition>,
    sampled: Instant,
    haptic: Haptic,
    cogging: Cogging,
    stage: Stage,
    /// Row of the stage.
    at: usize,
    operation: Operation,
    asked: u16,
    /// The last `READ_32` or `ERROR_FLAGS` value.
    last: u32,
    misses: u32,
    heard: Instant,
    /// When the stage began.
    entered: Instant,
    /// Until the next question.
    quiet: Instant,
    /// Until the next try.
    rest: Instant,
    outputs: Outputs,
    aside: Aside,
    aside_due: bool,
    aside_turn: Turn,
    pin_refused: bool,
    blocked: Blocked,
    /// How often a module that is given up is still told to switch its motor off.
    farewell: u8,
    driver_faults: u8,
    spoiled: u8,
    mark_misses: u8,
    drive: Drive,
    search: Search,
}

impl LeverModule {
    pub fn new(address: Address) -> Self {
        Self {
            address,
            orders: MotorOrders::default(),
            view: MotorView::default(),
            pressed: ModuleContacts::empty(),
            position: None,
            sampled: START,
            haptic: Haptic::default(),
            cogging: Cogging::default(),
            stage: Stage::Gone,
            at: 0,
            operation: Operation::GetAxis,
            asked: 0,
            last: 0,
            misses: 0,
            heard: START,
            entered: START,
            quiet: START,
            rest: START,
            outputs: Outputs::empty(),
            aside: Aside::Temperature,
            aside_due: false,
            aside_turn: Turn(0),
            pin_refused: false,
            blocked: Blocked::default(),
            farewell: 0,
            driver_faults: 0,
            spoiled: 0,
            mark_misses: 0,
            drive: Drive::default(),
            search: Search::new(START),
        }
    }

    pub const fn orders(&self) -> &MotorOrders {
        &self.orders
    }

    pub const fn orders_mut(&mut self) -> &mut MotorOrders {
        &mut self.orders
    }

    pub const fn view(&self) -> &MotorView {
        &self.view
    }

    pub const fn pressed(&self) -> ModuleContacts {
        self.pressed
    }

    /// The place of the lever, when it is known.
    pub const fn position(&self) -> Option<ChipPosition> {
        self.position
    }

    pub fn present(&self) -> bool {
        self.stage > Stage::Ready
    }

    pub fn joining(&self) -> bool {
        self.stage >= Stage::Probe && self.stage < Stage::Ready
    }

    pub fn waits_for_go(&self) -> bool {
        self.stage == Stage::Ready
    }

    /// It has a sample and the chip waits for the target made from it.
    pub const fn in_hurry(&self) -> bool {
        matches!(self.stage, Stage::Write | Stage::SearchWrite)
    }

    fn forget(&mut self, why: MotorFault) {
        // Perhaps only its answers are lost. The manual does not say whether talk with its neighbour counts for its
        // heartbeat.
        self.farewell = if self.stage >= Stage::Set { 3 } else { 0 };
        self.stage = Stage::Gone;
        self.blocked.limp = false;
        self.drive.forced = false;
        self.view.state = MotorState::Absent;
        self.view.fault = why;
        self.view.temperature = None;
        self.pressed = ModuleContacts::empty();
        self.outputs = Outputs::empty();
        self.position = None;
        self.aside_due = false;
        self.misses = 0;
    }

    /// `probe` whether a chip still runs with the address it had, or give one to a chip that has just been reset. That
    /// goes over the slow bus, so never while another one runs on this side: it would not understand it.
    pub fn join(&mut self, probe: bool, now: Instant) {
        self.drop_out();
        self.enter(if probe { Stage::Probe } else { Stage::Name }, now);
    }

    pub fn go(&mut self, now: Instant) {
        self.enter(Stage::Go, now);
    }

    /// Its reset line is down: there is nobody to talk to.
    pub fn drop_out(&mut self) {
        self.forget(self.view.fault);
        self.farewell = 0;
    }

    /// The question that keeps the chip awake while core 1 stands still. A motor that had a force loses it.
    pub fn stand_still(&self) -> Option<tmc::Frame> {
        if self.stage < Stage::Set {
            return None;
        }
        let armed = self.stage >= Stage::Arm && self.stage < Stage::Errors && !self.blocked.limp;
        Some(if armed {
            tmc::frame(
                self.address,
                Operation::SetAxis,
                Subject::parameter(P::TargetTorque),
                0,
            )
        } else {
            tmc::frame(
                self.address,
                Operation::GetAxis,
                Subject::parameter(P::StatusFlags),
                0,
            )
        })
    }

    /// A target from before the pause belongs to a place where the lever may no longer be: ask for the angle first.
    pub fn go_on(&mut self, now: Instant) {
        self.heard = now;
        if self.stage == Stage::Write {
            self.stage = Stage::Read;
        }
        if self.stage == Stage::SearchWrite {
            self.stage = Stage::SearchRead;
        }
    }

    const fn enter(&mut self, stage: Stage, now: Instant) {
        self.stage = stage;
        self.at = 0;
        self.misses = 0;
        self.aside_due = false;
        self.heard = now;
        self.quiet = now;
        self.entered = now;
    }

    // ---- Questions

    fn boot(&mut self, to: Address, command: BootCommand, value: u32, fast: bool) -> Talk {
        self.asked = u16::from(command as u8);
        let [a, b, c, d, e, f, g, h] = tmc::boot_frame(to, command, value);
        Talk {
            bytes: [a, b, c, d, e, f, g, h, 0],
            length: size_of::<tmc::BootFrame>(),
            fast,
        }
    }

    fn ask(&mut self, operation: Operation, subject: Subject, value: i32) -> Talk {
        self.operation = operation;
        self.asked = subject.get();
        Talk {
            bytes: tmc::frame(self.address, operation, subject, value),
            length: size_of::<tmc::Frame>(),
            fast: true,
        }
    }

    fn get(&mut self, parameter: P) -> Talk {
        self.ask(Operation::GetAxis, Subject::parameter(parameter), 0)
    }

    fn set(&mut self, parameter: P, value: i32) -> Talk {
        self.ask(Operation::SetAxis, Subject::parameter(parameter), value)
    }

    fn row(&mut self, rows: &[rows::Row]) -> Option<Talk> {
        let row = rows.get(self.at)?;
        Some(self.ask(row.operation, row.subject, row.value))
    }

    /// The next question, when there is one.
    pub fn next(&mut self, now: Instant) -> Option<Talk> {
        if self.stage == Stage::Gone && self.farewell > 0 {
            self.farewell -= 1;
            return Some(self.set(P::CommutationMode, tmc::MODE_OFF));
        }
        if matches!(self.stage, Stage::Gone | Stage::Ready) || now < self.quiet {
            return None;
        }
        if self.aside_due || self.stage == Stage::Rest {
            let rested = now >= self.rest && self.stage == Stage::Rest && !self.aside_due;
            let allowed = !self.blocked.latched && self.orders.wanted && self.orders.power;
            if !rested
                || !allowed
                || self
                    .view
                    .temperature
                    .is_some_and(|t| t >= Temperature::FADE)
            {
                return Some(self.ask_aside());
            }
            self.enter(Stage::Clear, now);
        }
        self.ask_stage()
    }

    fn ask_stage(&mut self) -> Option<Talk> {
        match self.stage {
            Stage::Probe | Stage::Contact => Some(self.get(P::StatusFlags)),
            Stage::Name => {
                // Byte 0 is the pin (1 = GPIO8), byte 1 the pause around an answer, then who asks and the new
                // address, DS p. 86
                let name = u32::from_be_bytes([self.address.get(), Address::HOST.get(), PAUSE, 1]);
                Some(self.boot(Address::NEW, BootCommand::BootstrapRs485, name, false))
            }
            Stage::Boot => {
                let row = BOOT.get(self.at)?;
                let value = if row.command != BootCommand::Read32 && row.mask != 0 {
                    (self.last & !row.mask) | row.value
                } else {
                    row.value
                };
                Some(self.boot(self.address, row.command, value, self.at > BAUD_ROW))
            }
            Stage::Go => Some(self.boot(self.address, GO.command, GO.value, true)),
            Stage::Set => self.row(&SETTINGS),
            Stage::Clear => self.row(&CLEAR),
            Stage::Sensor => Some(self.get(P::ExternalTemperature)),
            Stage::Align => Some(self.set(P::CommutationMode, tmc::MODE_ABN)),
            Stage::Aligned => Some(self.get(P::Abn1InitState)),
            Stage::Arm => self.row(&ARM),
            Stage::SearchRead | Stage::Read => Some(self.get(P::ActualPosition)),
            Stage::SearchWrite => Some(self.set(P::TargetPosition, self.drive.target.0)),
            Stage::Strong => self.row(&STRONG),
            Stage::Write if self.blocked.limp => Some(self.set(P::CommutationMode, tmc::MODE_OFF)),
            Stage::Write if self.drive.forced => {
                Some(self.set(P::TargetPosition, self.drive.target.0))
            }
            Stage::Write => Some(self.set(P::TargetTorque, 0)),
            Stage::Errors if self.at > 0 => Some(self.get(P::GdrvErrorFlags)),
            Stage::Errors => Some(self.get(P::ErrorFlags)),
            Stage::Off => Some(self.set(P::CommutationMode, tmc::MODE_OFF)),
            Stage::Gone | Stage::Ready | Stage::Rest => None,
        }
    }

    fn ask_aside(&mut self) -> Talk {
        // After a refused lamp another question first: the temperature must not wait for it.
        let changed = self.outputs ^ self.orders.outputs;
        let output = changed.iter().next().filter(|_| !self.pin_refused);
        self.aside = match output {
            Some(output) => Aside::Output {
                output,
                on: self.orders.outputs.contains(output),
            },
            None => self.aside_turn.question(),
        };
        match self.aside {
            Aside::Output { output, on } => {
                self.ask(Operation::SetOutput, Subject::pin(output.pin()), on.into())
            }
            Aside::Contact(contact) => {
                let pin = match contact {
                    ModuleContacts::FIRST => 10,
                    ModuleContacts::SECOND => 15,
                    _ => 16,
                };
                self.ask(Operation::GetInput, Subject::pin(pin), 0)
            }
            Aside::Temperature => self.get(P::ExternalTemperature),
            Aside::Errors => self.get(P::ErrorFlags),
        }
    }

    // ---- Answers

    /// The answer to the last question, shorter or empty when it did not come.
    pub fn heard(&mut self, answer: &[u8], now: Instant) {
        if self.stage == Stage::Gone {
            return;
        }
        self.view.reads += 1;
        let booting = self.stage < Stage::Contact && self.stage != Stage::Probe;
        let reply = if booting {
            let frame = answer.try_into().ok();
            let value = frame.and_then(|f| tmc::boot_answer(f, self.address));
            value.map(|value| Reply::Done(value.cast_signed()))
        } else {
            let frame = answer.try_into().ok();
            frame.and_then(|f| tmc::answer(f, self.address, self.operation))
        };
        let Some(reply) = reply else {
            return self.miss(!answer.is_empty(), now);
        };
        self.heard = now;
        self.misses = 0;
        if self.aside_due || self.stage == Stage::Rest {
            return self.heard_aside(reply);
        }
        match reply {
            // Outside the search and the drive a refusal is a mistake in this program, there the motor is off for a reason.
            Reply::Refused if self.stage >= Stage::Align && self.stage < Stage::Errors => {
                return self.enter(Stage::Errors, now);
            }
            Reply::Refused => {
                return self.give(MotorFault::Refused, Some(self.asked), now, TRY_AGAIN);
            }
            Reply::Done(value) if booting => self.take_boot(value.cast_unsigned(), now),
            Reply::Done(value) => self.take(value, now),
        }
        self.aside_due =
            self.stage >= Stage::Clear && !self.in_hurry() && self.stage != Stage::Errors;
    }

    fn miss(&mut self, garbled: bool, now: Instant) {
        self.view.lost += 1;
        self.misses += 1;
        let why = if garbled {
            MotorFault::Garbled
        } else {
            MotorFault::Silent
        };
        if self.stage == Stage::Sensor && garbled {
            // Two modules with the same number answer at once: they agree on everything but the temperature.
            self.at = 0;
            self.spoiled += 1;
            if self.spoiled >= 3 {
                return self.forget(why);
            }
        }
        if self.stage < Stage::Set {
            // Nothing is running yet: ask again, not too fast.
            self.quiet = now + micros(5000);
            let most = if self.stage == Stage::Contact { 60 } else { 10 };
            if self.misses >= most {
                self.forget(why);
            }
            return;
        }
        // More than one: a single miss after a pause of this core says nothing about the module.
        if self.misses >= 3 && since(now, self.heard) > LOST {
            self.forget(why);
        }
    }

    /// It answers, but cannot begin yet: ask again. The others wait for it, so not for ever.
    fn not_ready(&mut self, now: Instant) {
        self.quiet = now + micros(5000);
        if since(now, self.entered) >= READY_MOST {
            self.view.refused = Some(self.asked);
            self.forget(MotorFault::Refused);
        }
    }

    /// Motor off, and another try later.
    fn give(&mut self, why: MotorFault, detail: Option<u16>, now: Instant, pause: Duration) {
        self.enter(Stage::Off, now);
        self.view.fault = why;
        self.view.refused = detail;
        self.view.state = MotorState::Resting;
        self.position = None;
        self.blocked.limp = false;
        self.rest = now + pause;
    }

    /// Whether another row follows.
    const fn advance(&mut self, rows: usize) -> bool {
        self.at += 1;
        self.at < rows
    }

    fn take_boot(&mut self, value: u32, now: Instant) {
        if self.stage == Stage::Name {
            return self.enter(Stage::Boot, now);
        }
        if self.stage == Stage::Go {
            self.view.state = MotorState::Starting;
            self.enter(Stage::Contact, now);
            self.quiet = now + micros(20_000);
            return;
        }
        if let Some(row) = BOOT.get(self.at)
            && row.command == BootCommand::Read32
        {
            self.last = value;
            if value & row.mask != row.value {
                return self.not_ready(now);
            }
        }
        if [CLOCK_ROW, BAUD_ROW].contains(&self.at) {
            // The clock takes some ms, and nothing may be sent meanwhile.
            self.quiet = now + micros(15_000);
        }
        if !self.advance(BOOT.len()) {
            self.enter(Stage::Ready, now);
        }
    }

    fn take(&mut self, value: i32, now: Instant) {
        match self.stage {
            Stage::Probe => {
                self.view.state = MotorState::Starting;
                self.enter(Stage::Contact, now);
            }
            Stage::Contact => {
                self.contact(StatusFlags::from_bits_retain(value.cast_unsigned()), now);
            }
            Stage::Set => {
                if !self.advance(SETTINGS.len()) {
                    self.enter(Stage::Clear, now);
                }
            }
            Stage::Clear => {
                if !self.advance(CLEAR.len()) {
                    self.enter(Stage::Sensor, now);
                    self.spoiled = 0;
                }
            }
            Stage::Sensor => self.sensor(Temperature(low16(value)), now),
            Stage::Align => {
                self.enter(Stage::Aligned, now);
            }
            Stage::Aligned => {
                // Earlier it may still be the answer of the alignment before this one.
                if value == tmc::INIT_DONE && since(now, self.entered) >= ALIGN_LEAST {
                    self.enter(Stage::Arm, now);
                } else if since(now, self.entered) >= ALIGN_MOST {
                    self.give(
                        MotorFault::Refused,
                        Some(P::Abn1InitState as u16),
                        now,
                        TRY_AGAIN,
                    );
                }
            }
            Stage::Arm => {
                if !self.advance(ARM.len()) {
                    self.enter(Stage::SearchRead, now);
                    self.sampled = now;
                    self.search = Search::new(now);
                    self.cogging = Cogging::default();
                }
            }
            Stage::SearchRead => self.look(value, now),
            Stage::SearchWrite => self.stage = Stage::SearchRead,
            Stage::Strong => {
                if !self.advance(STRONG.len()) {
                    self.enter(Stage::Read, now);
                    self.view.state = MotorState::Running;
                    self.view.fault = MotorFault::None;
                    self.drive.forced = false;
                    self.blocked.limp = false;
                    self.cogging.finish();
                    self.haptic.restart();
                }
            }
            Stage::Read => self.sample(value, now),
            Stage::Write => self.stage = Stage::Read,
            Stage::Errors => self.errors(value.cast_unsigned(), now),
            Stage::Off => self.enter(Stage::Rest, now),
            Stage::Gone | Stage::Name | Stage::Boot | Stage::Ready | Stage::Go | Stage::Rest => {}
        }
    }

    fn contact(&mut self, flags: StatusFlags, now: Instant) {
        if !flags.contains(StatusFlags::ADC_CALIBRATED) {
            self.not_ready(now);
        } else if !flags.contains(StatusFlags::ABN1_AVAILABLE) {
            self.give(
                MotorFault::Refused,
                Some(P::StatusFlags as u16),
                now,
                TRY_AGAIN,
            );
        } else {
            self.enter(Stage::Set, now);
        }
    }

    fn sensor(&mut self, temperature: Temperature, now: Instant) {
        self.view.temperature = Some(temperature);
        if self.advance(SENSOR_READS) {
            return;
        }
        let why = if !self.orders.wanted {
            MotorFault::None
        } else if !self.orders.power {
            MotorFault::Charger
        } else if temperature >= Temperature::SHORTED {
            MotorFault::SensorShorted
        } else if temperature >= Temperature::STOP {
            MotorFault::MotorHot
        } else {
            self.view.state = MotorState::Searching;
            return self.enter(Stage::Align, now);
        };
        self.give(why, None, now, TRY_AGAIN);
    }

    /// One step of the search. A stop or a hand turns it round once, after that it lets go and tries again later.
    fn look(&mut self, at: i32, now: Instant) {
        let passed = since(now, self.sampled);
        self.sampled = now;
        let s = &mut self.search;
        let way = s.way;
        let zero = !s.progress.zeroed && at < FAR / 2 && at > -FAR / 2;
        if zero {
            self.cogging
                .renumber(ChipPosition(at), self.drive.target, passed);
            s.progress.zeroed = true;
            s.home = s.from - s.seen;
            s.low = at;
            s.high = at;
            s.place = at;
            s.mark(at, now);
        } else {
            self.cogging
                .learn(ChipPosition(at), self.drive.target, passed);
        }
        s.low = s.low.min(at);
        s.high = s.high.max(at);
        s.progress.counts |= s.high - s.low > DEGREE / 2;
        // An unplugged encoder can show its mark all the time (am26lv32e.pdf, open inputs read high): a zero counts only
        // once the angle has changed. A lever that stands on its mark goes on until then, and near it until the pull of its
        // magnets is known.
        if s.progress.zeroed && s.progress.counts && !s.returning && self.cogging.enough() {
            s.turn_back(at, now);
        }
        if s.returning && (s.home - at) * s.way <= DEGREE / 2 {
            return self.enter(Stage::Strong, now);
        }
        if s.way != way {
            self.cogging.turn_round();
        }
        if (at - s.mark) * s.way > DEGREE {
            s.mark(at, now);
            s.progress.obeyed = true;
        }
        let wrong = (at - s.mark) * s.way < -3 * DEGREE;
        if (wrong || since(now, s.marked) > BLOCKED) && self.stopped(wrong, at, now) {
            return;
        }
        let s = &mut self.search;
        s.seen = at;
        // The target goes at its own speed, but never far from the lever: a hand feels no spring that gets stronger.
        s.place += s.way * whole(SEARCH_SPEED * passed.as_ticks() as f32);
        s.place = s.place.min(at + LEAD).max(at - LEAD);
        let late = LATE + passed / 2;
        self.drive.target = self
            .cogging
            .trial(ChipPosition(at), ChipPosition(s.place), late);
        self.stage = Stage::SearchWrite;
    }

    /// The lever does not follow. True when this ends the search.
    fn stopped(&mut self, wrong: bool, at: i32, now: Instant) -> bool {
        let s = &mut self.search;
        if !wrong && !s.returning && s.progress.zeroed && s.progress.counts {
            // A stop or a hand before the magnets are known: the zero is what counts.
            let way = s.way;
            s.turn_back(at, now);
            if s.way != way {
                self.cogging.turn_round();
            }
            return false;
        }
        if !wrong && !s.returning && !s.turned {
            s.turned = true;
            s.way = -s.way;
            self.cogging.turn_round();
            s.place = at;
            s.mark(at, now);
            return false;
        }
        // Checked first: the chip calls its alignment done even when a hand kept the motor from turning, and then the force
        // has the wrong sign. Only a lever that has followed its motor may get the full force.
        let why = if wrong {
            MotorFault::WrongWay
        } else if s.returning {
            if s.progress.obeyed {
                // A hand has it, but the zero is known.
                self.enter(Stage::Strong, now);
                return true;
            }
            MotorFault::Held
        } else if s.high - s.low > 70 * DEGREE {
            // The mark comes once in a turn of the motor, and that is more than the travel. Three tries, then the belt has
            // to be moved.
            self.mark_misses += 1;
            self.blocked.latched = self.mark_misses >= 3;
            MotorFault::NoZeroMark
        } else {
            MotorFault::Held
        };
        self.give(why, None, now, TRY_AGAIN);
        true
    }

    /// A new angle of the lever, and the target made from it.
    fn sample(&mut self, at: i32, now: Instant) {
        let passed = since(now, self.sampled);
        // The travel is 89 degrees and the mark lies in it. No hand is faster than 100 rad/s, and 25 degrees are for a pause
        // of this core between the sample and here.
        let far = 25.0 * UNITS_PER_DEGREE + 100.0 * UNITS_PER_RAD * passed.as_secs_f32();
        let outside = !(-95 * DEGREE..=95 * DEGREE).contains(&at);
        let jumped = |old: ChipPosition| (at - old.0) as f32 > far || (old.0 - at) as f32 > far;
        if outside || self.position.is_some_and(jumped) {
            return self.give(MotorFault::Restarted, None, now, seconds(1));
        }
        self.position = Some(ChipPosition(at));
        self.sampled = now;
        self.stage = Stage::Write;
        if self.blocked.limp {
            return;
        }
        if !self.orders.power {
            return self.give(MotorFault::Charger, None, now, TRY_AGAIN);
        }
        self.aim(ChipPosition(at), passed);
    }

    fn aim(&mut self, at: ChipPosition, passed: Duration) {
        if !self.haptic.matches(self.orders.haptics) {
            self.haptic.choose(self.orders.haptics);
        }
        self.view.fault = self.sensor_fault();
        let was = self.drive;
        self.drive.forced = false;
        let feel = self.orders.haptics.feel.filter(|_| self.haptic.ready());
        let Some((ends, feel)) = self.orders.ends.zip(feel) else {
            return;
        };
        if self.view.fault != MotorFault::None {
            return;
        }
        if !ends.good_travel() {
            self.view.fault = MotorFault::Range;
            return;
        }
        let middle = ChipPosition::from_raw(ends.middle());
        let curve = self.orders.curve.as_ref();
        let id = curve.map(|active| active.id);
        if !was.forced || was.middle != middle || was.curve != id {
            self.haptic.restart();
        }
        let sign = away(ends, feel);
        let supply = Supply {
            share: self.view.temperature.map_or(0.0, Temperature::share),
            power: self.orders.budget,
        };
        let angle = Radians(sign * at.angle(middle).0);
        let curve = curve.map(|active| &active.curve);
        let cogging = &self.cogging;
        let magnets = |angle: Radians, speed: f32| {
            let place = middle.turned(Radians(sign * angle.0));
            NewtonMetres(sign * cogging.push(place, speed).0)
        };
        let target = self
            .haptic
            .step(Sample { angle, passed }, supply, curve, magnets);
        self.drive = Drive {
            target: middle.turned(Radians(sign * target.0)),
            forced: true,
            middle,
            curve: id,
        };
    }

    fn sensor_fault(&self) -> MotorFault {
        let Some(temperature) = self.view.temperature else {
            return MotorFault::SensorBroken;
        };
        // Once stopped it stays so until the motor has cooled down to where the force would fade.
        let stopped = self.view.fault == MotorFault::MotorHot && temperature > Temperature::FADE;
        if temperature >= Temperature::SHORTED {
            MotorFault::SensorShorted
        } else if stopped || temperature >= Temperature::STOP {
            MotorFault::MotorHot
        } else if temperature < Temperature::BROKEN {
            MotorFault::SensorBroken
        } else {
            MotorFault::None
        }
    }

    /// The chip has switched its motor off, or did not take a target.
    fn errors(&mut self, flags: u32, now: Instant) {
        if self.at == 0 {
            self.last = flags;
            if ErrorFlags::from_bits_retain(flags).contains(ErrorFlags::DRIVER) {
                self.at = 1;
                return;
            }
        }
        let last = ErrorFlags::from_bits_retain(self.last);
        let has = |error| last.contains(error);
        let why = if has(ErrorFlags::DRIVER) {
            MotorFault::Driver
        } else if has(ErrorFlags::MOTOR_HOT) {
            MotorFault::MotorHot
        } else if has(ErrorFlags::CHIP_HOT) {
            MotorFault::ChipHot
        } else {
            return self.give(MotorFault::Restarted, None, now, seconds(1));
        };
        let [a, b, c, d] = flags.to_le_bytes();
        let detail = (why == MotorFault::Driver).then_some(u16::from_le_bytes([a | c, b | d]));
        if self.position.is_some() {
            // The encoder still counts. The lever goes on without its motor until the desk starts again: a search for the
            // zero would take it out of the hand of somebody who drives.
            self.blocked.limp = true;
            self.drive.forced = false;
            self.view.fault = why;
            self.view.refused = detail;
            self.view.state = MotorState::Resting;
            return self.enter(Stage::Read, now);
        }
        if why == MotorFault::Driver {
            // Three times, then only a restart of the desk helps: a short does not go away by itself.
            self.driver_faults += 1;
            self.blocked.latched = self.driver_faults >= 3;
        }
        let times = if why == MotorFault::ChipHot { 3 } else { 1 };
        self.give(why, detail, now, TRY_AGAIN * times);
    }

    fn heard_aside(&mut self, reply: Reply) {
        self.aside_due = false;
        if self.stage == Stage::Rest {
            self.quiet = self.heard + millis(2);
        }
        let done = match reply {
            Reply::Done(value) => Some(value),
            Reply::Refused => None,
        };
        let switching = matches!(self.aside, Aside::Output { .. });
        self.pin_refused = switching && done.is_none();
        if !switching {
            self.aside_turn = Turn((self.aside_turn.0 + 1) % 8);
        }
        let Some(value) = done else {
            return;
        };
        match self.aside {
            Aside::Output { output, on } => self.outputs.set(output, on),
            // A contact pulls its pin down.
            Aside::Contact(contact) => self.pressed.set(contact, value == 0),
            Aside::Temperature => {
                let temperature = Temperature(low16(value));
                self.view.temperature = Some(temperature);
                if self.view.fault == MotorFault::MotorHot && temperature >= Temperature::SHORTED {
                    // The chip was first.
                    self.view.fault = MotorFault::SensorShorted;
                }
            }
            Aside::Errors => {
                let errors = ErrorFlags::from_bits_retain(value.cast_unsigned());
                let armed = self.stage > Stage::Align && self.stage < Stage::Errors;
                if errors.intersects(ErrorFlags::all()) && armed && !self.blocked.limp {
                    self.enter(Stage::Errors, self.heard);
                }
            }
        }
    }
}

/// 1 when the encoder counts up away from the driver. It shows in the stored ends.
fn away(ends: Ends, feel: Feel) -> f32 {
    let pulled = feel.table().kind == LeverKind::Brake;
    if (ends.high > ends.low) == pulled {
        -1.0
    } else {
        1.0
    }
}
