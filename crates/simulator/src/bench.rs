//! The whole desk on a bench: the firmware reaches it as it reaches the Pico.

use crate::board::{Chips, Register};
use crate::chip::State;
use crate::lever::Hand;
use crate::ribbons::{Ribbons, STEP_US};
use cab_bridge_firmware::config::Config;
use cab_bridge_firmware::haptic::{WEAK, milliamps};
use cab_bridge_firmware::hardware::{
    Analog, GamepadPort, Hardware, LampPower, Pin, SCL, SDA, Silent, desk,
};
use cab_bridge_firmware::health::Restart;
use cab_bridge_firmware::module::{ModuleId, Place, Side};
use cab_bridge_firmware::motors::MotorWires;
use cab_bridge_firmware::picture::{Area, BUFFER, HEIGHT, WIDTH};
use cab_bridge_firmware::platform::{Memory, Platform, RadioLink, Slot, Tone};
use cab_bridge_firmware::settings::{Image, SIZE};
use cab_bridge_firmware::shared::{Exchange, Shared};
use cab_bridge_firmware::state::Gamepad;
use cab_bridge_firmware::time::{Duration, Instant};
use cab_bridge_firmware::tmc::Parameter;
use cab_bridge_firmware::units::Percent;
use cab_bridge_firmware::wifi::{WifiNetwork, WifiProblem};
use std::collections::VecDeque;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A lock that a failed test does not spoil for the others.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug)]
enum Clock {
    /// The time of this computer, from a first value on.
    Real {
        start: std::time::Instant,
        first: u64,
    },
    /// Goes on when somebody waits.
    Made(AtomicU64),
}

/// The hand of the driver on a lever.
#[derive(Debug, Clone, Copy, Default)]
pub struct LeverHand {
    pub degrees: f64,
    pub contacts: u8,
}

/// One end of a line to the PC. What the PC took is gone from `outgoing`.
#[derive(Debug, Clone, Default)]
pub struct Pipe {
    pub open: bool,
    pub incoming: VecDeque<u8>,
    pub outgoing: VecDeque<u8>,
}

/// What the firmware did with a visitor of its network port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamOrder {
    Accept,
    Refuse(Vec<u8>),
    Close(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct Radio {
    /// The router works.
    pub on: bool,
    /// What the router gives to the desk.
    pub address: Ipv4Addr,
    pub joined: bool,
    /// It answers to its name in the home network, until it loses that.
    pub name: Option<String>,
    /// The own network of the desk.
    pub setup: bool,
}

/// What is around the Pico. A restart of it changes nothing here.
#[derive(Debug, Clone)]
pub struct World {
    pub chips: Chips,
    pub ribbons: Ribbons,
    pub hands: [LeverHand; 4],
    /// High = true.
    pub pins: [bool; 32],
    /// How often core 1 looked at each pin.
    pub looks: [u32; 32],
    pub vbus: i32,
    /// Potentiometers of the button panel, 12 bits.
    pub pots: [u16; 3],
    pub lamp_power: LampPower,
    pub tone: Option<Tone>,
    pub screen_light: Percent,
    pub status_lamp: bool,
    /// What the display shows, in the order of its bytes.
    pub panel: Vec<u16>,
    pub flash: [Image; 2],
    /// How many more times the flash takes nothing.
    pub flash_refuses: u8,
    /// Keeps the flash when the program ends.
    pub flash_file: Option<PathBuf>,
    /// The USB cable is out.
    pub unplugged: bool,
    pub cable: Pipe,
    pub stream: Pipe,
    pub visitor: bool,
    pub stream_orders: Vec<StreamOrder>,
    pub radio: Radio,
    /// The last report.
    pub gamepad: Option<Gamepad>,
    /// Something that would make the Pico wait or fail.
    pub faults: Vec<String>,
    /// How far the levers are in time, and what is less than a step of them.
    pub moved: u64,
    pub rest: f64,
}

/// Room in the USB library.
const CABLE_ROOM: usize = 256;

impl World {
    /// `desk` or a button panel without one.
    pub fn new(desk: bool) -> Self {
        let mut ribbons = Ribbons::default();
        for id in ModuleId::ALL {
            let chip = ribbons.chip(id);
            chip.there = desk && id.place == Place::First;
            // Instead of a second, for the sake of a quick test.
            chip.align_time = 50_000.0;
            // Near the place where the lever usually starts.
            chip.lever.mark = if id.side == Side::Left { 10.0 } else { -35.0 };
        }
        let mut world = Self {
            chips: Chips {
                desk,
                ..Chips::default()
            },
            ribbons,
            hands: [LeverHand::default(); 4],
            pins: [true; 32],
            looks: [0; 32],
            vbus: 20_000,
            pots: [2048; 3],
            lamp_power: LampPower::Off,
            tone: None,
            screen_light: Percent::ZERO,
            status_lamp: false,
            panel: vec![0; WIDTH * HEIGHT],
            flash: [[0xFF; SIZE]; 2],
            flash_refuses: 0,
            flash_file: None,
            unplugged: false,
            cable: Pipe::default(),
            stream: Pipe::default(),
            visitor: false,
            stream_orders: vec![],
            radio: Radio {
                on: true,
                address: Ipv4Addr::LOCALHOST,
                joined: false,
                name: None,
                setup: false,
            },
            gamepad: None,
            faults: vec![],
            moved: 0,
            rest: 0.0,
        };
        for id in ModuleId::ALL {
            // The brake lever is released.
            let at = if id.side == Side::Left { 4.0 } else { -44.3 };
            world.hand(id).degrees = at;
            world.ribbons.chip(id).lever.degrees = at;
        }
        world
    }

    pub fn hand(&mut self, id: ModuleId) -> &mut LeverHand {
        let place = ModuleId::ALL.iter().position(|other| *other == id);
        &mut self.hands[place.unwrap_or(0)]
    }

    /// A contact of the button panel, GPA0 to GPA7, then GPB0 to GPB7.
    pub fn press(&mut self, contact: usize, on: bool) {
        let port = &mut self.chips.panel.pressed[contact / 8];
        *port = *port & !(1 << (contact % 8)) | u8::from(on) << (contact % 8);
        if self.chips.desk {
            self.pins[usize::from(desk::PANEL_CHANGED.0)] = false;
        }
    }

    /// The Pico starts again, and with it everything that it drives.
    pub fn restart(&mut self) {
        for line in [Place::First, Place::Second] {
            self.ribbons.run(line, false);
        }
        self.lamp_power = LampPower::Off;
        self.tone = None;
        self.radio.joined = false;
        self.radio.setup = false;
        self.cable = Pipe::default();
        self.stream = Pipe::default();
        self.visitor = false;
        self.stream_orders.clear();
        self.moved = 0;
    }

    /// The time of the levers goes on with core 1. When this computer keeps that thread waiting, they wait too: on the Pico
    /// nothing does.
    fn move_levers(&mut self, now: u64) {
        self.rest += now.saturating_sub(self.moved).min(5000) as f64;
        self.moved = now;
        if self.rest < STEP_US {
            return;
        }
        for id in ModuleId::ALL {
            let LeverHand { degrees, contacts } = *self.hand(id);
            let chip = self.ribbons.chip(id);
            // Nobody touches a lever that looks for its zero.
            let weak = chip.get(Parameter::MaxTorque) <= milliamps(WEAK);
            chip.lever.hand = if chip.state == State::Running && chip.drives() && weak {
                Hand::Away
            } else {
                Hand::Puts(degrees)
            };
            chip.contacts = contacts;
        }
        while self.rest >= STEP_US {
            self.ribbons.step();
            self.rest -= STEP_US;
        }
    }
}

/// Core 1 stands still while the flash is written.
#[derive(Debug, Default)]
struct Pause {
    wanted: AtomicBool,
    standing: AtomicBool,
    /// Core 1 runs on a thread of its own.
    threaded: AtomicBool,
}

#[derive(Debug)]
pub struct Bench {
    clock: Clock,
    world: Mutex<World>,
    pause: Pause,
}

impl Bench {
    /// In the time of this computer.
    pub fn real(world: World, first_ms: u64) -> Arc<Self> {
        let clock = Clock::Real {
            start: std::time::Instant::now(),
            first: first_ms * 1000,
        };
        Arc::new(Self::with(world, clock))
    }

    /// In a time of its own, as fast as this computer can.
    pub fn quick(world: World) -> Arc<Self> {
        Arc::new(Self::with(world, Clock::Made(AtomicU64::new(0))))
    }

    fn with(world: World, clock: Clock) -> Self {
        Self {
            clock,
            world: Mutex::new(world),
            pause: Pause::default(),
        }
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        lock(&self.world)
    }

    /// Microseconds.
    pub fn now(&self) -> u64 {
        match &self.clock {
            Clock::Real { start, first } => {
                first + u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX)
            }
            Clock::Made(now) => now.load(Ordering::Relaxed),
        }
    }

    /// Bus transfers take their time on the core that waits for them.
    pub fn spin(&self, micros: u64) {
        match &self.clock {
            Clock::Made(now) => {
                now.fetch_add(micros, Ordering::Relaxed);
            }
            Clock::Real { .. } => {
                let end = self.now() + micros;
                while self.now() < end {
                    std::hint::spin_loop();
                }
            }
        }
    }

    /// Longer than that, without keeping the computer busy.
    pub fn sleep(&self, micros: u64) {
        match &self.clock {
            Clock::Made(_) => self.spin(micros),
            Clock::Real { .. } => std::thread::sleep(std::time::Duration::from_micros(micros)),
        }
    }

    /// Core 1 begins or ends on a thread of its own.
    pub fn run_apart(&self, apart: bool) {
        self.pause.threaded.store(apart, Ordering::SeqCst);
    }

    pub fn pause_wanted(&self) -> bool {
        self.pause.wanted.load(Ordering::SeqCst)
    }

    /// Core 1 tells that it reads nothing from the flash now.
    pub fn stand(&self, still: bool) {
        self.pause.standing.store(still, Ordering::SeqCst);
    }

    fn write_flash(&self, slot: Slot, image: &Image) {
        let apart = self.pause.threaded.load(Ordering::SeqCst);
        let wait = |still: bool| {
            self.pause.wanted.store(still, Ordering::SeqCst);
            while apart && self.pause.standing.load(Ordering::SeqCst) != still {
                std::thread::yield_now();
            }
        };
        wait(true);
        if apart {
            // Typical for a sector of the W25Q flash, 400 ms at most.
            self.sleep(45_000);
        }
        {
            let mut world = self.world();
            world.flash[slot as usize] = *image;
            if let Some(file) = &world.flash_file
                && let Err(e) = std::fs::write(file, world.flash.concat())
            {
                world.faults.push(format!("the flash: {e}"));
            }
        }
        wait(false);
    }
}

/// The desk as core 1 reaches it.
#[derive(Debug, Clone)]
pub struct Core1(pub Arc<Bench>);

impl Hardware for Core1 {
    fn now(&self) -> Instant {
        Instant::from_ticks(self.0.now())
    }

    fn wait(&mut self, length: Duration) {
        self.0.sleep(length.as_ticks());
    }

    fn high(&self, pin: Pin) -> bool {
        let mut world = self.0.world();
        let place = usize::from(pin.0);
        world.looks[place] = world.looks[place].wrapping_add(1);
        let bus = pin == SDA || pin == SCL;
        world.pins[place] && !(bus && world.chips.hangs && pin == SDA)
    }

    fn sample(&mut self, input: Analog) -> u16 {
        // 96 cycles at 48 MHz.
        self.0.spin(2);
        let world = self.0.world();
        if world.chips.desk {
            let steps = (world.vbus * 10 / 78 * 4095 / 3300).clamp(0, 4095);
            return if input == Analog::Gp28 {
                u16::try_from(steps).unwrap_or(0)
            } else {
                0
            };
        }
        world.pots[input as usize]
    }

    fn read(&mut self, chip: u8, register: u8, out: &mut [u8]) -> Result<(), Silent> {
        if !self.probe(chip) {
            return Err(Silent);
        }
        {
            let mut world = self.0.world();
            for (at, byte) in (register..).zip(out.iter_mut()) {
                let register = Register { chip, at };
                *byte = world.chips.read(register);
                if Chips::clears_word(register) {
                    world.pins[usize::from(desk::PANEL_CHANGED.0)] = true;
                }
            }
        }
        // Nine clocks of 400 kHz for each byte.
        self.0.spin(48 + 23 * out.len() as u64);
        Ok(())
    }

    fn write(&mut self, chip: u8, register: u8, data: &[u8]) -> Result<(), Silent> {
        if !self.probe(chip) {
            return Err(Silent);
        }
        {
            let mut world = self.0.world();
            // The highest bit asks a lamp chip to count on.
            let first = if chip & 0xFE == 0x44 {
                register & 0x1F
            } else {
                register
            };
            for (at, byte) in (first..).zip(data) {
                world.chips.write(Register { chip, at }, *byte);
            }
        }
        self.0.spin(23 * (data.len() as u64 + 1));
        Ok(())
    }

    fn probe(&mut self, chip: u8) -> bool {
        let (there, hangs) = {
            let world = self.0.world();
            (world.chips.has(chip), world.chips.hangs)
        };
        self.0.spin(if hangs { 5000 } else { 25 });
        there
    }

    fn lamp_power(&mut self, power: LampPower) {
        self.0.world().lamp_power = power;
    }

    fn send_frame(&mut self, frame: &str) {
        let cable = &mut self.0.world().cable;
        if cable.open && cable.outgoing.len() + frame.len() <= CABLE_ROOM {
            cable.outgoing.extend(frame.bytes());
        }
    }

    fn gamepad(&self) -> GamepadPort {
        GamepadPort::Ready
    }

    fn send_gamepad(&mut self, report: &Gamepad) {
        self.0.world().gamepad = Some(*report);
    }
}

impl MotorWires for Core1 {
    fn send(&mut self, side: Side, data: &[u8], fast: bool) {
        self.0.spin(data.len() as u64 * if fast { 10 } else { 87 });
        let now = self.0.now();
        let mut world = self.0.world();
        world.move_levers(now);
        world.ribbons.send(side, data, fast);
    }

    fn receive(&mut self, side: Side, data: &mut [u8]) -> usize {
        let now = self.0.now();
        let mut world = self.0.world();
        world.move_levers(now);
        world.ribbons.receive(side, data)
    }

    fn run(&mut self, line: Place, on: bool) {
        self.0.world().ribbons.run(line, on);
    }
}

/// The memory both cores share.
#[derive(Debug, Clone)]
pub struct Memo(Arc<Mutex<Shared>>);

impl Memo {
    pub fn new(config: &Config) -> Self {
        Self(Arc::new(Mutex::new(Shared::new(config))))
    }

    pub fn renew(&self, config: &Config) {
        *lock(&self.0) = Shared::new(config);
    }
}

impl Exchange for Memo {
    fn with<R>(&self, work: impl FnOnce(&mut Shared) -> R) -> R {
        work(&mut lock(&self.0))
    }
}

/// The desk as core 0 reaches it.
#[derive(Debug)]
pub struct Core0 {
    bench: Arc<Bench>,
    memo: Memo,
    part: Box<[u16; BUFFER]>,
    random: u32,
}

impl Core0 {
    /// `seed` stands for the noise that makes the passwords.
    pub fn new(bench: Arc<Bench>, memo: Memo, seed: u32) -> Self {
        Self {
            bench,
            memo,
            part: Box::new([0; BUFFER]),
            random: seed | 1,
        }
    }
}

impl Platform for Core0 {
    type Shared = Memo;
    const NAME: &'static str = "Pico 2 W";
    const HAS_RADIO: bool = true;

    fn shared(&self) -> &Memo {
        &self.memo
    }

    fn now(&self) -> Instant {
        Instant::from_ticks(self.bench.now())
    }

    fn random(&mut self) -> u32 {
        // Xorshift: any numbers will do.
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }

    fn high(&self, pin: Pin) -> bool {
        self.bench.world().pins[usize::from(pin.0)]
    }

    fn memory(&self) -> Memory {
        Memory {
            free: 200 * 1024,
            all: 400 * 1024,
        }
    }

    fn restarted(&self) -> Restart {
        Restart::PowerOn
    }

    fn load(&self, slot: Slot) -> Image {
        self.bench.world().flash[slot as usize]
    }

    fn store(&mut self, slot: Slot, image: &Image) -> bool {
        let refuses = self.bench.world().flash_refuses;
        if refuses > 0 {
            self.bench.world().flash_refuses = refuses - 1;
            return false;
        }
        self.bench.write_flash(slot, image);
        true
    }

    fn status_lamp(&mut self, on: bool) {
        self.bench.world().status_lamp = on;
    }

    fn tone(&mut self, tone: Option<Tone>) {
        self.bench.world().tone = tone;
    }

    fn screen_light(&mut self, brightness: Percent) {
        self.bench.world().screen_light = brightness;
    }

    fn picture_part(&mut self) -> Option<&mut [u16; BUFFER]> {
        Some(&mut self.part)
    }

    fn send_part(&mut self, area: Area) {
        let panel = &mut self.bench.world().panel;
        for (line, y) in self.part.chunks(area.w).zip(area.y..area.y + area.h) {
            let from = y * WIDTH + area.x;
            panel[from..from + area.w].copy_from_slice(line);
        }
    }

    fn cable_open(&self) -> bool {
        self.bench.world().cable.open
    }

    fn cable_read(&mut self) -> Option<u8> {
        self.bench.world().cable.incoming.pop_front()
    }

    fn cable_room(&self) -> usize {
        CABLE_ROOM - self.bench.world().cable.outgoing.len()
    }

    fn cable_write(&mut self, data: &[u8]) {
        let mut world = self.bench.world();
        world.cable.outgoing.extend(data);
        if world.cable.outgoing.len() > CABLE_ROOM {
            world.faults.push("the USB library would wait here".into());
        }
    }

    fn own_socket_powered(&mut self) -> bool {
        true
    }

    fn join_computer(&mut self, _: bool) {}

    fn stream_waits(&mut self) -> bool {
        self.bench.world().visitor
    }

    fn stream_refuse(&mut self, line: &[u8]) {
        let mut world = self.bench.world();
        world.visitor = false;
        world.stream_orders.push(StreamOrder::Refuse(line.to_vec()));
    }

    fn stream_accept(&mut self) {
        let mut world = self.bench.world();
        world.visitor = false;
        world.stream = Pipe {
            open: true,
            ..Pipe::default()
        };
        world.stream_orders.push(StreamOrder::Accept);
    }

    fn stream_open(&self) -> bool {
        self.bench.world().stream.open
    }

    fn stream_read(&mut self) -> Option<u8> {
        self.bench.world().stream.incoming.pop_front()
    }

    fn stream_unanswered(&self) -> usize {
        self.bench.world().stream.outgoing.len()
    }

    fn stream_write(&mut self, data: &[u8]) {
        /// `TCP_SND_BUF` of the Pico.
        const ROOM: usize = 8 * 1460;
        let mut world = self.bench.world();
        if world.stream.open {
            world.stream.outgoing.extend(data);
        }
        if world.stream.outgoing.len() > ROOM {
            world
                .faults
                .push("the Wi-Fi library would wait here".into());
        }
    }

    fn stream_close(&mut self) {
        let mut world = self.bench.world();
        if world.stream.open {
            let rest = world.stream.outgoing.drain(..).collect();
            world.stream = Pipe::default();
            world.stream_orders.push(StreamOrder::Close(rest));
        }
    }

    fn radio_join(&mut self, _: &[u8], _: &str, with_setup: bool) {
        let radio = &mut self.bench.world().radio;
        (radio.joined, radio.name) = (radio.on, None);
        radio.setup = with_setup;
    }

    fn radio_leave(&mut self) {
        self.bench.world().radio.joined = false;
    }

    fn radio_link(&self) -> RadioLink {
        let radio = &mut self.bench.world().radio;
        radio.joined &= radio.on;
        if !radio.joined {
            radio.name = None;
        }
        match (radio.on, radio.joined) {
            (_, true) => RadioLink::Up(radio.address),
            (true, false) => RadioLink::Down,
            (false, false) => RadioLink::Failed(WifiProblem::NotFound),
        }
    }

    fn radio_strength(&mut self) -> i32 {
        -60
    }

    fn radio_search(&mut self) {}

    fn radio_found(&mut self) -> Option<Vec<WifiNetwork>> {
        Some(vec![WifiNetwork {
            name: "desk-home-network-of-32-letters!".into(),
            rssi: -60,
            open: false,
        }])
    }

    fn radio_open_setup(&mut self, _: &str, _: &str) -> bool {
        let radio = &mut self.bench.world().radio;
        radio.setup = true;
        radio.joined = false;
        true
    }

    fn radio_announce(&mut self, name: &str) {
        self.bench.world().radio.name = Some(name.into());
    }
}
