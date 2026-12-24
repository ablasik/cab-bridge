//! What happened in the last seconds, for a rule that was broken after an hour.
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static LINES: Mutex<VecDeque<(Instant, String)>> = Mutex::new(VecDeque::new());

pub fn add(line: String) {
    let mut lines = LINES.lock().unwrap();
    lines.push_back((Instant::now(), line));
    while lines
        .front()
        .is_some_and(|l| l.0.elapsed() > Duration::from_secs(15))
    {
        lines.pop_front();
    }
}

/// With seconds before now.
pub fn print() {
    for (at, line) in LINES.lock().unwrap().iter() {
        println!("  -{:6.3} {line}", at.elapsed().as_secs_f32());
    }
}

struct Logger;

impl log::Log for Logger {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        if record.target().starts_with("dragon_bridge") {
            add(format!("app: {}", record.args()));
        }
    }
    fn flush(&self) {}
}

/// Also keep what the app logs.
pub fn start() {
    log::set_logger(&Logger).unwrap();
    log::set_max_level(log::LevelFilter::Info);
}
