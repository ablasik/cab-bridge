//! A clock that also counts while the computer sleeps, and that nobody can set. `Instant` stands still on a sleeping Mac
//! and on Linux, and the time of day can jump.
use std::time::Duration;

/// Time since some moment in the past.
#[cfg(unix)]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "nanoseconds of a second, always below 10^9"
)]
/// # Panics
///
/// Panics when the system has no such clock, which each system the app runs on has.
pub fn now() -> Duration {
    // man clock_gettime: on macOS CLOCK_UPTIME_RAW is this clock without the sleep.
    #[cfg(target_vendor = "apple")]
    const CLOCK: libc::clockid_t = libc::CLOCK_MONOTONIC_RAW;
    #[cfg(target_os = "linux")]
    const CLOCK: libc::clockid_t = libc::CLOCK_BOOTTIME;

    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is valid for the whole call. The clocks exist on every system the app runs on.
    let result = unsafe { libc::clock_gettime(CLOCK, &raw mut time) };
    assert_eq!(result, 0, "clock_gettime");
    Duration::new(time.tv_sec.cast_unsigned(), time.tv_nsec as u32)
}

/// `QueryPerformanceCounter` behind `Instant` counts "the time when the machine was in a sleep state":
/// learn.microsoft.com/windows/win32/sysinfo/acquiring-high-resolution-time-stamps
#[cfg(windows)]
pub fn now() -> Duration {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_the_speed_of_an_instant() {
        let (start, instant) = (now(), std::time::Instant::now());
        std::thread::sleep(Duration::from_millis(50));
        let (passed, real) = (now().checked_sub(start).unwrap(), instant.elapsed());
        assert!(passed.abs_diff(real) < Duration::from_millis(20));
    }
}
