//! The motor chip of a lever module, a TMC9660.

use crate::lever::{Lever, UNITS};
use cab_bridge_firmware::haptic::RATIO;
use cab_bridge_firmware::tmc::{
    self, ErrorFlags, Global, INIT_DONE, Operation, Parameter, StatusFlags,
};
use std::collections::BTreeMap;

const PARAMETERS: usize = 301;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Reset,
    Bootloader,
    Running,
}

/// What is broken about it.
#[derive(Debug, Clone, Copy, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one for each thing that can break"
)]
pub struct Damage {
    /// It never leaves its bootloader.
    pub boot_only: bool,
    /// Its motor is shorted.
    pub shorted: bool,
    /// The encoder: the count stands still and the mark is there all the time.
    pub unplugged: bool,
    /// It hears and obeys, but its answers get lost.
    pub mute: bool,
    /// Its heartbeat also counts what is meant for its neighbour: the manual does not say.
    pub nosy: bool,
    /// It refuses to switch a lamp.
    pub pinless: bool,
    /// An alignment that a hand has spoiled: the force has the wrong sign.
    pub turned: bool,
    /// Its current sensing never gets ready.
    pub uncalibrated: bool,
    /// Its clock never settles.
    pub no_clock: bool,
}

/// What the chip itself holds. A reset forgets it.
#[derive(Debug, Clone)]
struct Inside {
    address: u8,
    fast: bool,
    pointer: u32,
    memory: BTreeMap<u32, u32>,
    parameters: Vec<i32>,
    globals: [i32; 8],
    born: f64,
    aligned_from: f64,
    aligned: bool,
    /// What it says about its alignment. For a millisecond it still gives the old answer.
    done: bool,
    driver: u32,
    noise: i32,
}

impl Default for Inside {
    fn default() -> Self {
        Self {
            address: 1,
            fast: false,
            pointer: 0,
            memory: BTreeMap::new(),
            parameters: vec![0; PARAMETERS],
            globals: [0; 8],
            born: 0.0,
            aligned_from: 0.0,
            aligned: false,
            done: false,
            driver: 0,
            noise: 0,
        }
    }
}

/// How the target of its motor is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    Torque,
    Position,
}

#[derive(Debug, Clone)]
pub struct Chip {
    pub inside: ChipState,
    pub state: State,
    /// Somebody plugged a module in here.
    pub there: bool,
    /// Its switch MODULE NO is set to the second.
    pub second: bool,
    pub damage: Damage,
    /// When it last heard its own address.
    pub heard: f64,
    pub offset: i64,
    pub target: Target,
    /// Degrees the encoder has seen.
    pub counted: f64,
    /// In A: the current it wants from its motor.
    pub asked: f64,
    pub errors: u32,
    /// Closed ones.
    pub contacts: u8,
    /// GPIO 2 to 4 and 9 as bits 0 to 3.
    pub lamps: u8,
    pub temperature: i32,
    /// Microseconds.
    pub align_time: f64,
    pub lever: Lever,
}

/// Only the chip looks into it.
#[derive(Debug, Clone, Default)]
pub struct ChipState(Inside);

impl Default for Chip {
    fn default() -> Self {
        Self {
            inside: ChipState::default(),
            state: State::Reset,
            there: true,
            second: false,
            damage: Damage::default(),
            heard: 0.0,
            offset: 0,
            target: Target::Torque,
            counted: 0.0,
            asked: 0.0,
            errors: 0,
            contacts: 0,
            lamps: 0,
            temperature: 13216,
            align_time: 1e6,
            lever: Lever::default(),
        }
    }
}

struct Answer {
    status: u8,
    value: i32,
}

impl Answer {
    const fn new(status: u8, value: i32) -> Self {
        Self { status, value }
    }
}

const OK: u8 = 100;
const REFUSED: u8 = 3;

/// The last byte of a bootloader frame, as the firmware itself makes it. The examples in the manual prove this.
fn boot_answer(address: u8, value: u32) -> Vec<u8> {
    let [a, b, c, d] = value.to_be_bytes();
    let head = [255, address, 0, a, b, c, d];
    let sum = tmc::boot_sum(&head);
    head.into_iter().chain([sum]).collect()
}

impl Chip {
    pub fn get(&self, parameter: Parameter) -> i32 {
        self.inside.0.parameters[parameter as usize]
    }

    fn set(&mut self, parameter: Parameter, value: i32) {
        self.inside.0.parameters[parameter as usize] = value;
    }

    /// Whether its motor may push.
    pub fn drives(&self) -> bool {
        self.state == State::Running && self.get(Parameter::CommutationMode) != 0
    }

    fn position(&self) -> i64 {
        // It counts whole steps of its encoder.
        self.offset + (self.counted * UNITS / 819.2).floor() as i64 * 4096 / 5
    }

    /// Its reset line went up or down.
    pub fn reset(&mut self, on: bool, now: f64) {
        if on == (self.state != State::Reset) {
            return;
        }
        *self = Self {
            state: if on { State::Bootloader } else { State::Reset },
            there: self.there,
            second: self.second,
            damage: self.damage,
            inside: ChipState(Inside {
                born: now,
                ..Inside::default()
            }),
            counted: self.counted,
            contacts: self.contacts,
            temperature: self.temperature,
            align_time: self.align_time,
            lever: self.lever,
            ..Self::default()
        };
    }

    fn fail(&mut self, error: ErrorFlags) {
        self.errors |= error.bits();
        self.set(Parameter::CommutationMode, 0);
    }

    fn watch(&mut self, now: f64) {
        let limit = f64::from(self.inside.0.globals[Global::HeartbeatTimeout as usize]) * 1000.0;
        if self.inside.0.globals[Global::HeartbeatConfig as usize] != 0 && now - self.heard > limit
        {
            self.fail(ErrorFlags::HEARTBEAT);
        }
        if self.temperature >= self.get(Parameter::ExternalTemperatureShutdown) {
            self.fail(ErrorFlags::MOTOR_HOT);
        }
        if self.damage.shorted {
            self.fail(ErrorFlags::DRIVER);
            self.inside.0.driver = 1;
        }
    }

    fn current(&self) -> f64 {
        let most = f64::from(self.get(Parameter::MaxTorque)) / 1000.0;
        let amps = if self.target == Target::Position {
            let way = i64::from(self.get(Parameter::TargetPosition)) - self.position();
            let speed = self.lever.speed * 218_741.0 * f64::from(RATIO);
            let wanted = way as f64 * f64::from(self.get(Parameter::PositionP)) - speed;
            wanted * f64::from(self.get(Parameter::VelocityP)) / 16_777_216.0 * 78.0
                / 1024.0
                / 1000.0
        } else {
            f64::from(self.get(Parameter::TargetTorque)) / 1000.0
        };
        let sense = if self.damage.turned { -1.0 } else { 1.0 };
        sense * amps.clamp(-most, most)
    }

    /// 50 microseconds.
    pub fn step(&mut self, now: f64) {
        self.asked = 0.0;
        if self.drives() {
            self.watch(now);
            let passed = now - self.inside.0.aligned_from;
            if !self.inside.0.aligned && passed > 1000.0 {
                self.inside.0.done = false;
            }
            if !self.inside.0.aligned && passed > self.align_time {
                self.inside.0.aligned = true;
                self.inside.0.done = true;
            }
            if self.inside.0.aligned {
                self.asked = self.current();
            }
        }
        let passed = self.lever.step(self.asked);
        if !self.damage.unplugged {
            self.counted = self.lever.degrees;
        }
        let mark = passed || self.lever.on_mark() || self.damage.unplugged;
        if mark && self.get(Parameter::Abn1ClearOnNextNull) != 0 {
            self.offset -= self.position();
            self.set(Parameter::Abn1ClearOnNextNull, 0);
        }
    }

    /// The answer to a frame, empty when there is none.
    pub fn hear(&mut self, frame: &[u8], fast: bool, now: f64) -> Vec<u8> {
        if !self.there || now - self.inside.0.born < 50_000.0 {
            return vec![];
        }
        match self.state {
            State::Reset => vec![],
            State::Bootloader => self.hear_boot(frame, fast, now),
            State::Running => self.hear_question(frame, fast, now),
        }
    }

    fn hear_boot(&mut self, frame: &[u8], fast: bool, now: f64) -> Vec<u8> {
        const CLOCK: u32 = tmc::CONFIG + 24;
        let &[0x55, address, command, a, b, c, d, sum] = frame else {
            return vec![];
        };
        let right = tmc::boot_sum(&frame[..7]) == sum;
        if address != self.inside.0.address || !right || fast != self.inside.0.fast {
            return vec![];
        }
        let mut value = u32::from_be_bytes([a, b, c, d]);
        match command {
            255 => {
                assert_eq!(d, 1, "RS-485 on its usual pins");
                self.inside.0.address = a;
            }
            9 => {}
            11 => self.inside.0.pointer = value,
            12 => {
                let ready = if self.inside.0.pointer == CLOCK && !self.damage.no_clock {
                    1 << 30
                } else {
                    0
                };
                value = self
                    .inside
                    .0
                    .memory
                    .get(&self.inside.0.pointer)
                    .copied()
                    .unwrap_or(0)
                    | ready;
            }
            18 | 20 => {
                self.inside.0.memory.insert(self.inside.0.pointer, value);
                if self.inside.0.pointer == tmc::CONFIG + 6 {
                    assert!(self.inside.0.memory.contains_key(&CLOCK) && value >> 7 & 7 == 5);
                    self.inside.0.fast = true;
                }
                if self.inside.0.pointer == tmc::CONFIG + 8 && !self.damage.boot_only {
                    self.state = State::Running;
                    self.heard = now;
                }
            }
            other => panic!("the bootloader has no command {other}"),
        }
        boot_answer(self.inside.0.address, value)
    }

    fn hear_question(&mut self, frame: &[u8], fast: bool, now: f64) -> Vec<u8> {
        let &[address, operation, low, high, a, b, c, d, sum] = frame else {
            return vec![];
        };
        if address != self.inside.0.address || sum != tmc::sum(&frame[..8]) || !fast {
            return vec![];
        }
        self.heard = now;
        let subject = u16::from_be_bytes([high >> 4, low]);
        let value = i32::from_be_bytes([a, b, c, d]);
        let Answer { status, value } = self.obey(operation, subject, value, now);
        let [a, b, c, d] = value.to_be_bytes();
        let head = [255, self.inside.0.address, status, operation, a, b, c, d];
        let sum = tmc::sum(&head);
        head.into_iter().chain([sum]).collect()
    }

    fn obey(&mut self, operation: u8, subject: u16, value: i32, now: f64) -> Answer {
        const SET_AXIS: u8 = Operation::SetAxis as u8;
        const GET_AXIS: u8 = Operation::GetAxis as u8;
        const SET_GLOBAL: u8 = Operation::SetGlobal as u8;
        const SET_OUTPUT: u8 = Operation::SetOutput as u8;
        const GET_INPUT: u8 = Operation::GetInput as u8;
        match operation {
            SET_GLOBAL => self.inside.0.globals[usize::from(subject)] = value,
            SET_AXIS => self.write(subject, value, now),
            GET_AXIS => return Answer::new(OK, self.read(subject)),
            GET_INPUT => {
                let contact = if subject == 10 { 0 } else { subject - 14 };
                return Answer::new(OK, i32::from(self.contacts >> contact & 1 == 0));
            }
            SET_OUTPUT => {
                if self.damage.pinless {
                    return Answer::new(REFUSED, value);
                }
                let bit = if subject == 9 { 3 } else { subject - 2 };
                self.lamps = self.lamps & !(1 << bit) | u8::from(value != 0) << bit;
            }
            other => panic!("the chip has no operation {other}"),
        }
        Answer::new(OK, value)
    }

    fn write(&mut self, subject: u16, value: i32, now: f64) {
        const POSITION: u16 = Parameter::ActualPosition as u16;
        const ERRORS: u16 = Parameter::ErrorFlags as u16;
        const DRIVER: u16 = Parameter::GdrvErrorFlags as u16;
        const MODE: u16 = Parameter::CommutationMode as u16;
        const TARGET: u16 = Parameter::TargetPosition as u16;
        const TORQUE: u16 = Parameter::TargetTorque as u16;
        let place = usize::from(subject);
        match subject {
            POSITION => self.offset += i64::from(value) - self.position(),
            ERRORS => self.errors &= !value.cast_unsigned(),
            DRIVER => self.inside.0.driver &= !value.cast_unsigned(),
            _ => {
                if subject == MODE && value != self.inside.0.parameters[place] {
                    self.inside.0.aligned_from = now;
                    self.inside.0.aligned = false;
                }
                if subject == TARGET {
                    self.target = Target::Position;
                } else if subject == TORQUE {
                    self.target = Target::Torque;
                }
                self.inside.0.parameters[place] = value;
            }
        }
    }

    fn read(&mut self, subject: u16) -> i32 {
        const POSITION: u16 = Parameter::ActualPosition as u16;
        const ERRORS: u16 = Parameter::ErrorFlags as u16;
        const DRIVER: u16 = Parameter::GdrvErrorFlags as u16;
        const STATUS: u16 = Parameter::StatusFlags as u16;
        const HEAT: u16 = Parameter::ExternalTemperature as u16;
        const ALIGNED: u16 = Parameter::Abn1InitState as u16;
        match subject {
            POSITION => self.position() as i32,
            ERRORS => self.errors.cast_signed(),
            DRIVER => self.inside.0.driver.cast_signed(),
            STATUS => {
                let mut ready = StatusFlags::ADC_CALIBRATED | StatusFlags::ABN1_AVAILABLE;
                ready.set(StatusFlags::ADC_CALIBRATED, !self.damage.uncalibrated);
                ready.bits().cast_signed()
            }
            HEAT => {
                self.inside.0.noise = (self.inside.0.noise * 5 + 3) % 17;
                self.temperature + self.inside.0.noise
            }
            ALIGNED if self.inside.0.done => INIT_DONE,
            ALIGNED => 1,
            _ => self.inside.0.parameters[usize::from(subject)],
        }
    }
}
