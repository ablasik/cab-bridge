//! One clock for everything: the 64-bit timer of the RP2350 in microseconds, which never starts again at 0.

pub type Instant = fugit::MonotonicTimerInstantU64<1_000_000>;
pub type Duration = fugit::MicrosDurationU64;

pub const fn micros(length: u64) -> Duration {
    Duration::from_ticks(length)
}

pub const fn millis(length: u64) -> Duration {
    Duration::from_ticks(length * 1000)
}

pub const fn seconds(length: u64) -> Duration {
    millis(length * 1000)
}

/// The time from `then` until `now`, nothing when the two cores disagree about which was first.
pub fn since(now: Instant, then: Instant) -> Duration {
    now.checked_duration_since(then)
        .unwrap_or(Duration::from_ticks(0))
}

/// A fixed rhythm: a late call does not move the next ones.
#[derive(Debug, Clone, Copy)]
pub struct Rhythm {
    period: Duration,
    due: Option<Instant>,
}

impl Rhythm {
    pub const fn new(period: Duration) -> Self {
        Self { period, due: None }
    }

    pub fn due(&mut self, now: Instant) -> bool {
        // After a long stop: do not make up for it.
        let from = match self.due {
            Some(due) if now < due => return false,
            Some(due) if since(now, due) <= self.period * 5 => due,
            _ => now,
        };
        self.due = Some(from + self.period);
        true
    }
}
