//! The virtual desk: the real firmware as a process, the real app logic without its window, and a small MQTT broker in
//! place of SimRail. `cargo tool virtual-desk [name]` runs the scenarios, see docs/7-software.mdx.
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test with its own small numbers, which ends at the first fault"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod app;
mod damage;
mod desk;
mod game;
mod scenarios;
mod soak;
mod trace;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut wanted: Vec<_> = scenarios::ALL
        .iter()
        .filter(|(name, _)| args.is_empty() || args.iter().any(|a| a == name))
        .collect();
    // Takes hours, so only by its name.
    let soak: (&str, scenarios::Scenario) = ("soak", soak::soak);
    if args.iter().any(|a| a == soak.0) {
        wanted.push(&soak);
    }
    assert!(!wanted.is_empty(), "unknown scenario");
    desk::prepare();
    std::panic::set_hook(Box::new(|_| {})); // reported below

    // Every desk keeps one processor core busy, like core 1 of the Pico, and needs it for its timing.
    let workers = std::thread::available_parallelism().map_or(1, |n| (n.get() / 3).clamp(1, 5));
    let (next, failed) = (Arc::new(AtomicUsize::new(0)), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some((name, run)) = wanted.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let start = Instant::now();
                    let result = std::panic::catch_unwind(run);
                    let seconds = start.elapsed().as_secs_f32();
                    match result {
                        Ok(notes) => println!("ok    {name} ({seconds:.0} s) {notes}"),
                        Err(e) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                            let text = e.downcast_ref::<String>().cloned();
                            let text = text.or(e.downcast_ref::<&str>().map(|s| s.to_string()));
                            println!("FAIL  {name} ({seconds:.0} s) {}", text.unwrap_or_default());
                        }
                    }
                }
            });
        }
    });
    let failed = failed.into_inner();
    println!("{} scenarios, {failed} failed", wanted.len());
    std::process::exit(i32::from(failed > 0));
}

/// Wait for something to become true. Returns how long it took.
pub fn wait(what: &str, limit: Duration, mut done: impl FnMut() -> bool) -> Duration {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < limit, "no {what} within {limit:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
    start.elapsed()
}

/// Held while a process starts or a port is opened: on macOS a process can inherit a port that is just being opened, and
/// keeps it.
pub static START: Mutex<()> = Mutex::new(());

pub fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
