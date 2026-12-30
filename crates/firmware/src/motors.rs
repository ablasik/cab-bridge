//! Starts the lever modules one after the other, then asks them in turn. Both sides work side by side: neither waits for
//! the other.

use crate::module::{ModuleId, ModuleSet, Place, Side};
use crate::motor::{LeverModule, Talk};
use crate::time::{Duration, Instant, millis, seconds, since};
use crate::tmc::{self, Address};

/// The wires: pins and UARTs on the Pico, a simulation in the tests.
pub trait MotorWires {
    /// Sends and lets go of the bus at once. What came before is thrown away.
    fn send(&mut self, side: Side, data: &[u8], fast: bool);
    /// Takes what has arrived, at most as much as fits. Returns how much that was.
    fn receive(&mut self, side: Side, data: &mut [u8]) -> usize;
    /// The reset line of the first or the second module, of both sides.
    fn run(&mut self, line: Place, on: bool);
}

const RESET: Duration = millis(20);
const WAKE: Duration = millis(100);
const RETRY: Duration = seconds(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Off,
    Probe,
    Reset,
    Wake1,
    Join1,
    Wake2,
    Join2,
    Run,
}

/// A question that waits for its answer.
#[derive(Debug, Clone, Copy)]
struct Question {
    module: Place,
    talk: Talk,
    since: Option<Instant>,
    answer: tmc::Frame,
    got: usize,
}

/// The modules on one ribbon.
#[derive(Debug, Clone)]
struct Ribbon {
    side: Side,
    first: LeverModule,
    second: LeverModule,
    question: Option<Question>,
    /// The one that was asked last.
    turn: Place,
}

impl Ribbon {
    fn new(side: Side) -> Self {
        let [first, second] = Address::MODULES;
        Self {
            side,
            first: LeverModule::new(first),
            second: LeverModule::new(second),
            question: None,
            turn: Place::First,
        }
    }

    const fn module(&self, place: Place) -> &LeverModule {
        match place {
            Place::First => &self.first,
            Place::Second => &self.second,
        }
    }

    const fn module_mut(&mut self, place: Place) -> &mut LeverModule {
        match place {
            Place::First => &mut self.first,
            Place::Second => &mut self.second,
        }
    }

    const fn modules(&self) -> [&LeverModule; 2] {
        [&self.first, &self.second]
    }

    const fn modules_mut(&mut self) -> [&mut LeverModule; 2] {
        [&mut self.first, &mut self.second]
    }

    fn silent(&self) -> bool {
        self.modules().iter().all(|module| !module.present())
    }

    fn joining(&self) -> bool {
        self.modules().iter().any(|module| module.joining())
    }

    /// This place has a module, or should have one.
    fn expects(&self, place: Place, found: ModuleSet) -> bool {
        self.module(place).orders().wanted || found.has(ModuleId::new(self.side, place))
    }

    fn drop_out(&mut self) {
        self.question = None;
        self.modules_mut()
            .into_iter()
            .for_each(LeverModule::drop_out);
    }

    fn talk(&mut self, wires: &mut impl MotorWires, now: Instant) {
        if !self.listen(wires, now) {
            return;
        }
        // First the one whose chip waits for the target made from its last sample, then in turn.
        let places = [self.turn.other(), self.turn];
        let hurry = places
            .into_iter()
            .find(|place| self.module(*place).in_hurry());
        let mut next = hurry.and_then(|place| self.ask(place, now));
        if next.is_none() {
            next = places.into_iter().find_map(|place| self.ask(place, now));
            self.turn = next.as_ref().map_or(self.turn, |question| question.module);
        }
        if let Some(question) = &next {
            wires.send(self.side, question.talk.bytes(), question.talk.fast());
        }
        self.question = next;
    }

    fn ask(&mut self, module: Place, now: Instant) -> Option<Question> {
        let talk = self.module_mut(module).next(now)?;
        Some(Question {
            module,
            talk,
            since: None,
            answer: tmc::Frame::default(),
            got: 0,
        })
    }

    /// True when the bus is free for another question.
    fn listen(&mut self, wires: &mut impl MotorWires, now: Instant) -> bool {
        let Some(question) = &mut self.question else {
            return true;
        };
        let length = question.talk.bytes().len();
        if let Some(rest) = question.answer.get_mut(question.got..length) {
            question.got += wires.receive(self.side, rest);
        }
        // Start the clock only now: the time of the question can be old when its frame goes out.
        let asked = *question.since.get_or_insert(now);
        if question.got < length && since(now, asked) < Talk::WAIT {
            return false;
        }
        let Question {
            module,
            answer,
            got,
            ..
        } = *question;
        self.question = None;
        self.module_mut(module)
            .heard(answer.get(..got).unwrap_or_default(), now);
        true
    }
}

pub struct Motors<W> {
    wires: W,
    left: Ribbon,
    right: Ribbon,
    phase: Phase,
    /// When the phase began.
    entered: Instant,
    tried: Instant,
    /// The side that starts again, or both.
    only: Option<Side>,
    /// One of its modules still has its address.
    answered: bool,
    /// Every place was asked once.
    searched: bool,
    /// Since the start.
    found: ModuleSet,
}

impl<W: MotorWires> Motors<W> {
    pub fn new(wires: W) -> Self {
        let start = Instant::from_ticks(0);
        Self {
            wires,
            left: Ribbon::new(Side::Left),
            right: Ribbon::new(Side::Right),
            phase: Phase::Off,
            entered: start,
            tried: start,
            only: None,
            answered: false,
            searched: false,
            found: ModuleSet::empty(),
        }
    }

    pub const fn wires(&mut self) -> &mut W {
        &mut self.wires
    }

    pub const fn searched(&self) -> bool {
        self.searched
    }

    pub const fn found(&self) -> ModuleSet {
        self.found
    }

    const fn ribbon(&self, side: Side) -> &Ribbon {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    const fn ribbon_mut(&mut self, side: Side) -> &mut Ribbon {
        match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }

    pub const fn module(&self, id: ModuleId) -> &LeverModule {
        self.ribbon(id.side).module(id.place)
    }

    pub const fn module_mut(&mut self, id: ModuleId) -> &mut LeverModule {
        self.ribbon_mut(id.side).module_mut(id.place)
    }

    /// 20 V are there and may be used. Without them the lever boards are dead, and the lines go down at once.
    pub fn power(&mut self, on: bool, now: Instant) {
        if on && self.phase == Phase::Off {
            self.begin(now);
        } else if !on && self.phase != Phase::Off {
            self.down();
            self.phase = Phase::Off;
        }
    }

    /// As often as possible: an answer waits in the UART, which holds 32 bytes.
    pub fn poll(&mut self, now: Instant) {
        if self.phase == Phase::Off {
            return;
        }
        self.steps(now);
        self.left.talk(&mut self.wires, now);
        self.right.talk(&mut self.wires, now);
    }

    /// What keeps the chips of a side awake while core 1 stands still.
    pub fn stand_still(&self, side: Side) -> impl Iterator<Item = tmc::Frame> {
        let modules = self.ribbon(side).modules().into_iter();
        modules.filter_map(LeverModule::stand_still)
    }

    /// After that every answer that was on its way is old, and nobody was asked for a while.
    pub fn go_on(&mut self, now: Instant) {
        for ribbon in [&mut self.left, &mut self.right] {
            ribbon.question = None;
            ribbon
                .modules_mut()
                .into_iter()
                .for_each(|module| module.go_on(now));
        }
    }

    const fn enter(&mut self, phase: Phase, now: Instant) {
        self.phase = phase;
        self.entered = now;
    }

    fn down(&mut self) {
        self.wires.run(Place::First, false);
        self.wires.run(Place::Second, false);
        self.left.drop_out();
        self.right.drop_out();
    }

    fn begin(&mut self, now: Instant) {
        self.down();
        self.only = None;
        self.enter(Phase::Reset, now);
    }

    fn joining(&self) -> bool {
        self.left.joining() || self.right.joining()
    }

    fn steps(&mut self, now: Instant) {
        let passed = since(now, self.entered);
        match self.phase {
            Phase::Off => {}
            Phase::Probe => self.probe(now),
            Phase::Reset => {
                if passed >= RESET {
                    self.wires.run(Place::First, true);
                    self.enter(Phase::Wake1, now);
                }
            }
            Phase::Wake1 => {
                if self.only.is_some() || passed >= WAKE {
                    self.join(Place::First, now);
                    self.enter(Phase::Join1, now);
                }
            }
            Phase::Join1 => {
                if !self.joining() {
                    self.wires.run(Place::Second, true);
                    self.enter(Phase::Wake2, now);
                }
            }
            Phase::Wake2 => {
                if passed >= WAKE {
                    self.join(Place::Second, now);
                    self.enter(Phase::Join2, now);
                }
            }
            Phase::Join2 => {
                if !self.joining() {
                    self.start(now);
                }
            }
            Phase::Run => {
                self.note_found();
                if since(now, self.tried) >= RETRY && !self.joining() {
                    self.tried = now;
                    self.retry(now);
                }
            }
        }
    }

    /// Lets the modules at this place on the sides that start take their address.
    fn join(&mut self, place: Place, now: Instant) {
        let (only, found) = (self.only, self.found);
        for ribbon in [&mut self.left, &mut self.right] {
            let here = only.is_none_or(|only| only == ribbon.side);
            // A first module that comes back only now has no address either and would take that of the second: ask only when
            // there is a second.
            let alone = only.is_some() && place == Place::Second && !ribbon.expects(place, found);
            if here && !alone {
                ribbon.module_mut(place).join(false, now);
            }
        }
    }

    fn probe(&mut self, now: Instant) {
        // Also one that is given up again before the other has been asked.
        self.answered |= self.only.is_some_and(|only| !self.ribbon(only).silent());
        if self.joining() {
            return;
        }
        if self.answered {
            return self.enter(Phase::Run, now);
        }
        self.wires.run(Place::Second, false);
        self.enter(Phase::Wake1, now);
    }

    fn note_found(&mut self) {
        for id in ModuleId::ALL {
            let module = self.module(id);
            self.found
                .set(id.into(), self.found.has(id) || module.present());
        }
    }

    fn start(&mut self, now: Instant) {
        for id in ModuleId::ALL {
            let module = self.module_mut(id);
            if module.waits_for_go() {
                module.go(now);
            }
        }
        self.note_found();
        self.searched = true;
        self.tried = now;
        self.enter(Phase::Run, now);
    }

    /// The whole side is silent, and its second reset line is free for a new start.
    fn lost(&self, side: Side) -> bool {
        let ribbon = self.ribbon(side);
        let places = [Place::First, Place::Second];
        ribbon.silent()
            && places
                .iter()
                .any(|place| ribbon.expects(*place, self.found))
            && !self.ribbon(side.other()).second.present()
    }

    /// A module that fell silent. One that was reset has no address any more, and two of those on a side would answer
    /// together.
    fn retry(&mut self, now: Instant) {
        if self.left.silent() && self.right.silent() {
            return self.begin(now);
        }
        let sides = [Side::Left, Side::Right];
        if let Some(side) = sides.into_iter().find(|side| self.lost(*side)) {
            // After a break of the ribbon both may still run. Only when none does, they start again.
            for module in self.ribbon_mut(side).modules_mut() {
                module.join(true, now);
            }
            self.only = Some(side);
            self.answered = false;
            return self.enter(Phase::Probe, now);
        }
        // shortcut: a module that lost its supply beside a running one on its side, or while the second place of the other
        // side is in use, comes back only with a restart of the desk. Worth more code when a desk with three motors is built.
        for id in ModuleId::ALL {
            let module = self.module_mut(id);
            if module.orders().wanted && !module.present() {
                module.join(true, now);
            }
        }
    }
}
