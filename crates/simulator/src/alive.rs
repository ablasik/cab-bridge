//! The whole firmware in the time of this computer, for the window of the app: a person operates it, and the app is
//! connected to it as to a desk with a cable. Its line and its page are two ports of this computer beside each other.

use crate::bench::World;
use crate::game::Game;
use crate::whole::Whole;
use cab_bridge_firmware::buttons::{Buttons, PANEL_CONTACTS};
use cab_bridge_firmware::http::{Received, Request};
use cab_bridge_firmware::module::{ModuleId, Place, Side};
use std::collections::VecDeque;
use std::io::{ErrorKind, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const DRIVE: ModuleId = ModuleId::LEFT_FIRST;
const BRAKE: ModuleId = ModuleId::new(Side::Right, Place::First);
/// From the middle to each stop, in degrees.
const REACH: f64 = 44.3;
/// The contacts of the two knobs.
const MENU: [usize; 2] = [2, 1];
const LIGHTS: [usize; 2] = [9, 8];
/// Low while the menu knob is pressed.
const PUSH: usize = 11;

/// What a hand does on the desk.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hand {
    /// From 0 at the driver to 1.
    Drive(f64),
    /// From 0, released, to 1, emergency.
    Brake(f64),
    /// By its bit in the protocol, pressed for a moment.
    Button(u8),
    Menu(i32),
    Lights(i32),
    /// The menu knob goes down or up.
    Push(bool),
    /// A simple game begins or ends. It needs the port of the real one.
    Game(bool),
}

/// The pixels of the screen in the byte order of the panel.
pub type Pixels = Arc<Vec<u16>>;

/// Runs until it is dropped.
pub struct AliveDesk {
    address: SocketAddr,
    hands: Sender<Hand>,
    pixels: Arc<Mutex<Pixels>>,
    stop: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

struct Doors {
    line: TcpListener,
    page: TcpListener,
}

/// Two free ports beside each other.
fn doors() -> std::io::Result<Doors> {
    let mut last = std::io::Error::from(ErrorKind::AddrInUse);
    for _ in 0..50 {
        let line = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        match TcpListener::bind((Ipv4Addr::LOCALHOST, line.local_addr()?.port() + 1)) {
            Ok(page) => return Ok(Doors { line, page }),
            Err(e) => last = e,
        }
    }
    Err(last)
}

struct Visit {
    text: String,
    socket: TcpStream,
}

impl AliveDesk {
    /// `changed` is called when the screen shows something new.
    ///
    /// # Errors
    /// When the system gives it no ports or no thread.
    pub fn start(changed: impl Fn() + Send + 'static) -> std::io::Result<Self> {
        let Doors { line, page } = doors()?;
        line.set_nonblocking(true)?;
        let address = line.local_addr()?;
        let (hands, orders) = channel();
        let (visits, visitors) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let pixels = Arc::new(Mutex::new(Pixels::default()));
        page.set_nonblocking(true)?;
        let stopped = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("virtual-desk-page".into())
            .spawn(move || receive(&page, &visits, &stopped))?;
        let mut running = Running {
            whole: Whole::new(World::new(true)),
            line,
            client: None,
            unsent: Vec::new(),
            orders,
            visitors,
            game: Game::on(1883),
            pixels: Arc::clone(&pixels),
            plan: VecDeque::new(),
            free: 0,
        };
        let stopped = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("virtual-desk".into())
            .spawn(move || running.run(&stopped, &changed))?;
        Ok(Self {
            address,
            hands,
            pixels,
            stop,
            thread,
        })
    }

    /// The address of its line. The page is one port higher.
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn touch(&self, hand: Hand) {
        // A desk that ended feels nothing.
        self.hands.send(hand).unwrap_or_default();
    }

    /// What the screen shows, empty before the first picture.
    pub fn pixels(&self) -> Pixels {
        let pixels = self.pixels.lock();
        Arc::clone(&pixels.unwrap_or_else(PoisonError::into_inner))
    }

    pub fn runs(&self) -> bool {
        !self.thread.is_finished()
    }
}

impl Drop for AliveDesk {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Reads the requests for the page. A browser opens connections that it uses later, so each one has a thread.
fn receive(page: &TcpListener, visits: &Sender<Visit>, stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        let Ok((socket, _)) = page.accept() else {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        };
        let visits = visits.clone();
        std::thread::spawn(move || {
            if let Some(visit) = read_request(socket) {
                drop(visits.send(visit));
            }
        });
    }
}

fn read_request(mut socket: TcpStream) -> Option<Visit> {
    socket.set_nonblocking(false).ok()?;
    let limit = Some(Duration::from_secs(5));
    socket.set_read_timeout(limit).ok()?;
    socket.set_write_timeout(limit).ok()?;
    let (mut bytes, mut some) = (Vec::new(), [0; 4096]);
    loop {
        let got = socket.read(&mut some).ok().filter(|got| *got > 0)?;
        bytes.extend(&some[..got]);
        // The desk answers to its own names only.
        let text = String::from_utf8_lossy(&bytes);
        let host = text.lines().find(|line| line.starts_with("Host: "));
        let name = host.and_then(|line| line.strip_prefix("Host: ").map(str::to_owned));
        let text = name.map_or_else(
            || text.clone().into_owned(),
            |name| text.replace(&name, "192.168.7.1"),
        );
        match Request::read(text.as_bytes()) {
            Received::Whole(_) => return Some(Visit { text, socket }),
            Received::Part => {}
            Received::Bad => return None,
        }
    }
}

/// A part of what a hand does.
#[derive(Clone, Copy)]
enum Move {
    Pin(usize, bool),
    /// A button by its bit.
    Button(u8, bool),
}

/// A move, and how many milliseconds nothing follows it.
struct Planned {
    what: Move,
    stays: u64,
}

struct Running {
    whole: Whole,
    line: TcpListener,
    client: Option<TcpStream>,
    unsent: Vec<u8>,
    orders: Receiver<Hand>,
    visitors: Receiver<Visit>,
    game: Game,
    pixels: Arc<Mutex<Pixels>>,
    /// One move after the other, however fast the clicks come.
    plan: VecDeque<Planned>,
    /// When the next of them may come.
    free: u64,
}

impl Running {
    fn put(&self, id: ModuleId, place: f64) {
        let degrees = REACH * (2.0 * place.clamp(0.0, 1.0) - 1.0);
        self.whole.world().hand(id).degrees = degrees;
    }

    /// As its owner does it once, so that everything can be tried at once.
    fn calibrate(&mut self) {
        self.whole.go(4000);
        for (lever, id) in [(0, DRIVE), (1, BRAKE)] {
            for (point, place) in [("low", 0.0), ("high", 1.0)] {
                self.put(id, place);
                self.whole.go(300);
                let form = format!("lever={lever}&point={point}");
                self.whole.ask("POST", "/api/calibrate", &form);
            }
        }
        self.put(DRIVE, 0.5);
        self.put(BRAKE, 0.0);
        self.whole.go(500);
        self.whole.read.clear();
    }

    fn run(&mut self, stop: &AtomicBool, changed: &impl Fn()) {
        const LATE: Duration = Duration::from_millis(200);
        self.calibrate();
        self.touch(Hand::Game(true));
        let mut driven = Instant::now();
        let (mut began, mut first) = (Instant::now(), self.whole.bench.now());
        let mut restarts = self.whole.restarts;
        while !stop.load(Ordering::Relaxed) {
            let passed = |began: Instant| u64::try_from(began.elapsed().as_micros()).unwrap_or(0);
            let behind = (first + passed(began)).saturating_sub(self.whole.bench.now());
            if Duration::from_micros(behind) > LATE {
                // The computer slept or is too busy: go on from here.
                (began, first) = (Instant::now(), self.whole.bench.now());
            }
            while self.whole.bench.now() < first + passed(began) {
                self.follow_plan();
                self.whole.round();
            }
            if self.whole.restarts != restarts {
                // As with a real one, the cable is lost for a moment.
                restarts = self.whole.restarts;
                self.client = None;
            }
            self.talk();
            while let Ok(visit) = self.visitors.try_recv() {
                self.answer(visit);
            }
            while let Ok(hand) = self.orders.try_recv() {
                self.touch(hand);
            }
            if self.game.runs() && driven.elapsed() > Duration::from_millis(100) {
                driven = Instant::now();
                self.game.drive();
            }
            if self.show() {
                changed();
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    /// The line to the app.
    fn talk(&mut self) {
        if let Ok((socket, _)) = self.line.accept()
            && socket.set_nonblocking(true).is_ok()
        {
            self.unsent.clear();
            self.client = Some(socket);
        }
        self.unsent.append(&mut self.whole.read);
        let mut heard = Vec::new();
        let open = self
            .client
            .as_mut()
            .is_some_and(|socket| exchange(socket, &mut self.unsent, &mut heard));
        if !open {
            self.client = None;
            self.unsent.clear();
        }
        let mut world = self.whole.world();
        world.cable.open = open;
        world.cable.incoming.extend(heard);
    }

    fn answer(&mut self, mut visit: Visit) {
        let answer = self.whole.send(&visit.text, false);
        // A browser that is gone needs no answer.
        drop(visit.socket.write_all(answer.head().as_bytes()));
        for part in answer.body() {
            drop(visit.socket.write_all(part.as_bytes()));
        }
    }

    fn touch(&mut self, hand: Hand) {
        match hand {
            Hand::Drive(place) => self.put(DRIVE, place),
            Hand::Brake(place) => self.put(BRAKE, place),
            Hand::Button(bit) => {
                self.plan(Move::Button(bit, true), 150);
                self.plan(Move::Button(bit, false), 50);
            }
            // The port is taken while the real game runs. Then the desk drives that one.
            Hand::Game(true) => self.game.try_start().unwrap_or_default(),
            Hand::Game(false) => self.game.stop(),
            Hand::Menu(clicks) => self.turn(MENU, clicks),
            Hand::Lights(clicks) => self.turn(LIGHTS, clicks),
            // Down as long as the firmware needs to see it, however short the click is.
            Hand::Push(down) => self.plan(Move::Pin(PUSH, !down), 60),
        }
    }

    fn plan(&mut self, what: Move, stays: u64) {
        self.plan.push_back(Planned { what, stays });
    }

    /// The two contacts of a knob close and open one after the other.
    fn turn(&mut self, [a, b]: [usize; 2], clicks: i32) {
        let (first, second) = if clicks > 0 { (a, b) } else { (b, a) };
        for _ in 0..clicks.abs() {
            for (pin, high) in [
                (first, false),
                (second, false),
                (first, true),
                (second, true),
            ] {
                self.plan(Move::Pin(pin, high), 4);
            }
        }
    }

    /// One move at most for each round. A round can take longer than a move: core 1 would see only the last of several, and
    /// clicks of a knob would be lost.
    fn follow_plan(&mut self) {
        let now = self.whole.bench.now();
        if now < self.free {
            return;
        }
        let Some(Planned { what, stays }) = self.plan.pop_front() else {
            return;
        };
        self.free = now + stays * 1000;
        match what {
            Move::Pin(pin, high) => self.whole.world().pins[pin] = high,
            Move::Button(bit, on) => self.press(bit, on),
        }
    }

    fn press(&self, bit: u8, on: bool) {
        let module = match bit {
            0..=2 => Some((DRIVE, bit)),
            36..=38 => Some((BRAKE, bit - 36)),
            _ => None,
        };
        let button = Buttons::from_bits_retain(1 << bit);
        let mut world = self.whole.world();
        if let Some((id, contact)) = module {
            let contacts = &mut world.hand(id).contacts;
            *contacts = *contacts & !(1 << contact) | u8::from(on) << contact;
        } else if let Some(contact) = PANEL_CONTACTS.iter().position(|one| *one == button) {
            world.press(contact, on);
        }
    }

    /// True when the picture is another one.
    fn show(&mut self) -> bool {
        let Some(screen) = self.whole.station.screen() else {
            return false;
        };
        let now = screen.canvas().pixels();
        let mut shown = self.pixels.lock().unwrap_or_else(PoisonError::into_inner);
        let new = shown.as_slice() != now;
        if new {
            *shown = Arc::new(now.to_vec());
        }
        new
    }
}

/// Sends and reads what goes without waiting. False when the other end is gone.
fn exchange(socket: &mut TcpStream, unsent: &mut Vec<u8>, heard: &mut Vec<u8>) -> bool {
    /// What the app does not read in a second.
    const MOST: usize = 16 * 1024;
    let waits = |e: &std::io::Error| e.kind() == ErrorKind::WouldBlock;
    while !unsent.is_empty() {
        match socket.write(unsent) {
            Ok(sent) => drop(unsent.drain(..sent)),
            Err(e) if waits(&e) => break,
            Err(_) => return false,
        }
    }
    if unsent.len() > MOST {
        unsent.clear();
    }
    let mut some = [0; 1024];
    loop {
        match socket.read(&mut some) {
            Ok(0) => return false,
            Ok(got) => heard.extend(&some[..got]),
            Err(e) => return waits(&e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings are saved in each round of the clicks once, so that the clicks meet rounds of every length.
    #[test]
    fn no_click_of_a_knob_gets_lost_while_the_settings_are_saved() {
        let (_hands, orders) = channel();
        let (_visits, visitors) = channel();
        let mut running = Running {
            whole: Whole::new(World::new(true)),
            line: TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap(),
            client: None,
            unsent: Vec::new(),
            orders,
            visitors,
            game: Game::new(),
            pixels: Arc::default(),
            plan: VecDeque::new(),
            free: 0,
        };
        running.whole.go(4000);
        let turn = |running: &mut Running| {
            let state = running.whole.station.desk().state();
            i32::from(state.menu_knob.turn)
        };
        for save in 0..100 {
            let before = turn(&mut running);
            for clicks in [-1, 1, 1, 1, 1] {
                running.touch(Hand::Menu(clicks));
            }
            for round in 0..200 {
                if round == save {
                    running.whole.station.desk().save();
                }
                running.follow_plan();
                running.whole.round();
            }
            let clicks = (turn(&mut running) - before).rem_euclid(24);
            assert_eq!(clicks, 3, "saved in round {save}");
        }
    }
}
