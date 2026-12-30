//! The firmware as a program of this computer, with a desk around it. Lines on standard input move the desk. The
//! virtual desk starts it: `virtual-desk-firmware <flash file> [<first milliseconds>]`, see docs/7-software.mdx.
#![expect(
    clippy::exit,
    clippy::expect_used,
    clippy::panic,
    reason = "a test ends at the first thing that no desk does"
)]

#[cfg_attr(unix, path = "cable_unix.rs")]
#[cfg_attr(windows, path = "cable_windows.rs")]
mod cable;
mod hand;
mod links;

use cab_bridge_firmware::chips::find_desk;
use cab_bridge_firmware::config::Config;
use cab_bridge_firmware::controls::Controls;
use cab_bridge_firmware::desk::Desk;
use cab_bridge_firmware::http::{Ends, Received, Request};
use cab_bridge_firmware::module::Side;
use cab_bridge_firmware::motors::MotorWires as _;
use cab_bridge_firmware::settings::SIZE;
use cab_bridge_firmware::station::Station;
use cab_bridge_simulator::bench::{Bench, Core0, Core1, Memo, World};
use cab_bridge_simulator::whole::{body, screen_text};
use std::hash::{BuildHasher as _, RandomState};
use std::io::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::Duration;

/// A line for the test.
pub fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{line}").expect("the test listens");
}

/// What only core 0 can do.
pub enum Task {
    /// A request as it comes over the network.
    Answer(Box<Visit>),
    Screen,
    /// It waits in a library, so many milliseconds.
    Stall(u64),
    Restart,
}

pub struct Visit {
    pub text: String,
    pub ends: Ends,
}

/// What stays when the Pico starts again.
#[derive(Clone)]
pub struct Now {
    bench: Arc<Mutex<Arc<Bench>>>,
    /// Leave the computer to others during a long run: both cores sleep between their work.
    gentle: Arc<AtomicBool>,
    /// When the watchdog was fed, in milliseconds of the bench.
    fed: Arc<AtomicU64>,
}

impl Now {
    pub fn bench(&self) -> Arc<Bench> {
        Arc::clone(&self.bench.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn be_gentle(&self) {
        self.gentle.store(true, Ordering::Relaxed);
    }

    fn take(&self, bench: &Arc<Bench>) {
        self.fed.store(bench.now() / 1000, Ordering::SeqCst);
        *self.bench.lock().unwrap_or_else(PoisonError::into_inner) = Arc::clone(bench);
    }

    /// Whether core 0 has not fed the watchdog in time.
    pub fn hangs(&self) -> bool {
        const LIMIT: u64 = 15_000;
        // Read the feed time first. Core 0 may feed the watchdog at any moment, and the clock must be read after it.
        let fed = self.fed.load(Ordering::SeqCst);
        (self.bench().now() / 1000).saturating_sub(fed) > LIMIT
    }
}

fn first_world(file: &str) -> World {
    let mut world = World::new(std::env::var_os("VIRTUAL_PANEL").is_none());
    if let Ok(content) = std::fs::read(file) {
        for (slot, image) in world.flash.iter_mut().zip(content.as_chunks::<SIZE>().0) {
            *slot = *image;
        }
    }
    world.flash_file = Some(file.into());
    world
}

#[expect(
    clippy::infinite_loop,
    reason = "the hand ends the program with its input"
)]
fn main() {
    let mut arguments = std::env::args().skip(1);
    let file = arguments.next().expect("the file with the flash");
    let first = arguments.next().and_then(|ms| ms.parse().ok());
    // A core that fails would leave the other one running.
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        usual(info);
        say(&format!("fault {}", info.to_string().replace('\n', " ")));
        std::process::exit(101);
    }));
    let mut bench = Bench::real(first_world(&file), first.unwrap_or(0));
    let now = Now {
        bench: Arc::new(Mutex::new(Arc::clone(&bench))),
        gentle: Arc::default(),
        fed: Arc::default(),
    };
    now.take(&bench);
    let (tasks, for_core0) = mpsc::channel();
    let hands = now.clone();
    std::thread::spawn(move || hand::listen(&hands, &tasks));
    loop {
        run(&bench, &now, &for_core0);
        say("restart");
        let mut world = bench.world().clone();
        world.restart();
        bench = Bench::real(world, 0);
        now.take(&bench);
    }
}

/// Until the Pico starts again.
fn run(bench: &Arc<Bench>, now: &Now, tasks: &Receiver<Task>) {
    let mut core1 = Core1(Arc::clone(bench));
    let on_main_board = find_desk(&mut core1);
    let memo = Memo::new(&Config::default());
    let seed = RandomState::new().hash_one(std::process::id());
    let seed = u32::try_from(seed >> 32).unwrap_or(1);
    let core0 = Core0::new(Arc::clone(bench), memo.clone(), seed);
    let desk = Desk::new(core0, on_main_board);
    memo.renew(&desk.config);
    let config = desk.config.clone();
    let ended = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut controls = Controls::new(core1.clone(), core1, &config, on_main_board);
            bench.run_apart(true);
            while !ended.load(Ordering::SeqCst) {
                if bench.pause_wanted() {
                    keep_watch(bench, &mut controls);
                }
                controls.poll(&memo);
                if now.gentle.load(Ordering::Relaxed) {
                    bench.sleep(100);
                }
            }
            bench.run_apart(false);
        });
        scope.spawn(|| links::carry(bench, &ended));
        serve(Station::new(desk), bench, now, tasks);
        ended.store(true, Ordering::SeqCst);
    });
}

/// While the flash is written, core 1 only sends what it has prepared.
fn keep_watch(bench: &Bench, controls: &mut Controls<Core1, Core1>) {
    let vigil = controls.stand_still();
    bench.stand(true);
    while bench.pause_wanted() {
        for (side, frames) in [Side::Left, Side::Right].into_iter().zip(&vigil) {
            for frame in frames {
                controls.wires().send(side, frame, true);
                bench.spin(400);
            }
        }
        bench.sleep(8000);
    }
    bench.stand(false);
    controls.go_on();
}

/// Core 0.
fn serve(mut station: Station<Core0>, bench: &Bench, now: &Now, tasks: &Receiver<Task>) {
    if let Some(screen) = station.screen() {
        screen.canvas().follow();
    }
    loop {
        if station.poll().is_some() {
            return;
        }
        if station.is_alive() {
            now.fed.store(bench.now() / 1000, Ordering::SeqCst);
        }
        for fault in bench.world().faults.drain(..) {
            say(&format!("fault {fault}"));
        }
        match tasks.try_recv() {
            Ok(Task::Answer(visit)) => {
                let Received::Whole(request) = Request::read(visit.text.as_bytes()) else {
                    panic!("no request: {}", visit.text);
                };
                let answer = station.answer(&request, visit.ends);
                let text = body(&answer).replace('\n', " ");
                say(&format!(
                    "answer {} {text}",
                    answer.status().line().split(' ').next().unwrap_or_default()
                ));
            }
            Ok(Task::Screen) => {
                let screen = station.screen().map(|screen| screen_text(screen.canvas()));
                say(&format!("screen {}", screen.unwrap_or_default()));
            }
            Ok(Task::Stall(ms)) => std::thread::sleep(Duration::from_millis(ms)),
            Ok(Task::Restart) => return,
            Err(_) => {}
        }
        // This computer has other work too.
        let gentle = now.gentle.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_micros(if gentle { 1000 } else { 50 }));
    }
}
