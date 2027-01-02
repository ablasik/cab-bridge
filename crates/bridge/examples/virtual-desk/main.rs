//! The virtual desk: the real firmware as a process, the real app logic without its window, and a small MQTT broker in
//! place of SimRail. `cargo tool virtual-desk [name]` runs the scenarios, see docs/7-software.mdx.
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test with its own small numbers, which ends at the first fault"
)]

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

mod app;
/// The app reads what the desk says about itself with these types, so the real firmware is read with them here.
#[path = "../../../app/src/controller.rs"]
#[expect(dead_code, reason = "the window needs more of it")]
mod controller;
mod damage;
mod desk;
mod scenarios;
mod soak;
mod trace;

/// What `controller` needs from the app.
mod feels {
    pub const DRAGON_CRUISE: u8 = 4;
}

/// One of several equal shares of the scenarios, for computers that work side by side.
struct Part {
    number: usize,
    of: usize,
}

impl Part {
    /// Reads `2/3`, the second of three.
    fn read(text: &str) -> Option<Self> {
        let (number, of) = text.split_once('/')?;
        let part = Self {
            number: number.parse().ok()?,
            of: of.parse().ok()?,
        };
        (1..=part.of).contains(&part.number).then_some(part)
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let part = args.iter().position(|a| a == "--part").map(|at| {
        let text = args.drain(at..).nth(1).unwrap_or_default();
        Part::read(&text).expect("--part comes last and takes a share such as 2/3")
    });
    let mut wanted: Vec<_> = scenarios::ALL
        .iter()
        .filter(|(name, _)| args.is_empty() || args.iter().any(|a| a == name))
        .collect();
    // Takes hours, so only by its name.
    let soak: (&str, scenarios::Scenario) = ("soak", soak::soak);
    if args.iter().any(|a| a == soak.0) {
        wanted.push(&soak);
    }
    for name in &args {
        assert!(
            wanted.iter().any(|(known, _)| known == name),
            "unknown scenario {name}"
        );
    }
    // Every third one and not a third in a row: long scenarios stand together in the list.
    if let Some(Part { number, of }) = part {
        wanted = wanted.into_iter().skip(number - 1).step_by(of).collect();
    }
    desk::prepare();
    std::panic::set_hook(Box::new(|what| {
        // The panic of a scenario is reported below. In a thread of the app or the desk nobody else would notice it.
        if !IN_SCENARIO.get() {
            STRAY.fetch_add(1, Ordering::Relaxed);
            println!("FAIL  a thread beside the scenarios: {what}");
        }
    }));

    // Every desk keeps one processor core busy, like core 1 of the Pico, and needs it for its timing.
    let workers = std::thread::available_parallelism().map_or(1, |n| (n.get() / 3).clamp(1, 5));
    let (next, failed) = (Arc::new(AtomicUsize::new(0)), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                IN_SCENARIO.set(true);
                while let Some((name, run)) = wanted.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if report(name, *run) == Outcome::Failed {
                        failed.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    let (failed, stray) = (failed.into_inner(), STRAY.load(Ordering::Relaxed));
    println!("{} scenarios, {failed} failed", wanted.len());
    if stray > 0 {
        println!("{stray} threads beside them failed");
    }
    std::process::exit(i32::from(failed + stray > 0));
}

/// Panics in threads that run no scenario.
static STRAY: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static IN_SCENARIO: Cell<bool> = const { Cell::new(false) };
}

#[derive(PartialEq, Eq)]
enum Outcome {
    Passed,
    Failed,
}

/// Run one scenario and say how it ended.
fn report(name: &str, run: scenarios::Scenario) -> Outcome {
    let start = Instant::now();
    let result = std::panic::catch_unwind(run);
    let seconds = start.elapsed().as_secs_f32();
    match result {
        Ok(notes) => {
            println!("ok    {name} ({seconds:.0} s) {notes}");
            Outcome::Passed
        }
        Err(e) => {
            let text = e.downcast_ref::<String>().cloned();
            let text = text.or_else(|| {
                e.downcast_ref::<&str>()
                    .map(std::string::ToString::to_string)
            });
            println!("FAIL  {name} ({seconds:.0} s) {}", text.unwrap_or_default());
            Outcome::Failed
        }
    }
}

/// Wait for something to become true. Returns how long it took.
///
/// # Panics
///
/// Panics when it is not true within `limit`, which fails the scenario.
pub fn wait(what: &str, limit: Duration, mut done: impl FnMut() -> bool) -> Duration {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < limit, "no {what} within {limit:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
    start.elapsed()
}

pub use cab_bridge_simulator::game::START;

pub fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
