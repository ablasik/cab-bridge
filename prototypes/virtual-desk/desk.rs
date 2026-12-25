//! The desk: a process with the real firmware (host.cpp), and the hands of the driver.
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::{sleep, wait};

/// Raw angles of the drive lever: braking end, neutral, full power. The travel crosses 0, and the angle falls
/// towards power, as on the real module.
const TRAVEL: (f64, f64, f64) = (300.0, 0.55, -910.0);

fn file(name: &str) -> PathBuf {
    let dir = std::env::var("VIRTUAL_DESK").expect("start this with pnpm virtual-desk");
    PathBuf::from(dir).join(name)
}

pub struct Desk {
    process: Child,
    panel: bool,
    neutral: f64,
    lines: Arc<Mutex<Vec<String>>>,
    flash: PathBuf,
}

/// Flash of a desk with calibrated levers, English texts and Wi-Fi.
static READY: OnceLock<Vec<u8>> = OnceLock::new();

/// Set a new desk up the way the owner does: DragonBridge and the web page use the same requests.
pub fn prepare() {
    let mut desk = Desk::fresh();
    desk.tell("angle 0 4000"); // no detail of the desk may depend on where the levers are at the first start
    // The sensors are asked for the first time a second after the start.
    let uncalibrated = "\"status\":4";
    wait("sensors", Duration::from_secs(5), || {
        desk.ask("/api/state", "").matches(uncalibrated).count() == 2
    });
    desk.set_up(0, &[("low", 0.0), ("neutral", TRAVEL.1), ("high", 1.0)]);
    desk.set_up(1, &[("low", 0.0), ("high", 1.0)]);
    assert!(
        desk.ask("/wifi/join", "ssid=home&pass=12345678")
            .starts_with("200")
    );
    wait("stored Wi-Fi", Duration::from_secs(5), || {
        desk.ask("/api/config", "").contains("\"ssid\":\"home\"")
    });
    READY.set(std::fs::read(&desk.flash).unwrap()).unwrap();
}

impl Desk {
    pub fn new() -> Self {
        Self::with_flash(READY.get().unwrap(), 0, false)
    }

    /// `clock` is the first value of millis().
    pub fn with_clock(clock: u32) -> Self {
        Self::with_flash(READY.get().unwrap(), clock, false)
    }

    /// The button panel without a desk, at its first start.
    pub fn panel() -> Self {
        Self::with_flash(&[], 0, true)
    }

    /// A desk at its first start, nothing is calibrated.
    pub fn fresh() -> Self {
        Self::with_flash(&[], 0, false)
    }

    fn with_flash(content: &[u8], clock: u32, panel: bool) -> Self {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let flash = file(&format!("flash-{}-{number}.bin", std::process::id()));
        std::fs::remove_file(&flash).ok();
        if !content.is_empty() {
            std::fs::write(&flash, content).unwrap();
        }
        let mut desk = Self {
            process: Self::start(&flash, clock, panel),
            panel,
            neutral: TRAVEL.1,
            lines: Default::default(),
            flash,
        };
        desk.listen();
        desk
    }

    fn start(flash: &PathBuf, clock: u32, panel: bool) -> Child {
        let mut command = Command::new(file("firmware"));
        command
            .arg(flash)
            .arg(clock.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if panel {
            command.env("VIRTUAL_PANEL", "1");
        }
        // Freed memory is given back soon, or its size would say nothing.
        command.env("ASAN_OPTIONS", "quarantine_size_mb=1");
        let _one = crate::START.lock().unwrap();
        command.spawn().unwrap()
    }

    fn listen(&mut self) {
        let (out, lines) = (self.process.stdout.take().unwrap(), self.lines.clone());
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if !line.starts_with("answer") && !line.starts_with("screen") {
                    crate::trace::add(format!("desk: {line}"));
                }
                lines.lock().unwrap().push(line);
            }
        });
    }

    /// The cable is the only supply: the Pico goes off, and on again.
    pub fn lose_power(&mut self) {
        self.process.kill().unwrap();
        self.process.wait().unwrap();
    }
    pub fn power_on(&mut self) {
        self.lines.lock().unwrap().clear();
        self.process = Self::start(&self.flash, 0, self.panel);
        self.listen();
    }

    pub fn tell(&mut self, line: &str) {
        crate::trace::add(format!("hand: {line}"));
        if writeln!(self.process.stdin.as_mut().unwrap(), "{line}").is_err() {
            panic!("the firmware ended: {}", self.process.wait().unwrap());
        }
    }

    /// The newest line that starts with `word`.
    fn heard(&self, word: &str) -> Option<String> {
        let lines = self.lines.lock().unwrap();
        lines
            .iter()
            .rev()
            .find_map(|l| l.strip_prefix(word))
            .map(|l| l.trim_start().to_string())
    }

    fn answer(&mut self, line: &str, word: &str) -> String {
        self.lines.lock().unwrap().retain(|l| !l.starts_with(word));
        self.tell(line);
        wait(word, Duration::from_secs(5), || self.heard(word).is_some());
        self.heard(word).unwrap()
    }

    /// Path of the serial port.
    pub fn usb(&self) -> String {
        wait("USB port", Duration::from_secs(10), || {
            self.heard("usb ").is_some()
        });
        self.heard("usb ").unwrap()
    }
    pub fn forget_usb(&self) {
        self.lines
            .lock()
            .unwrap()
            .retain(|l| !l.starts_with("usb "));
    }
    pub fn stream(&self) -> u16 {
        wait("Wi-Fi stream", Duration::from_secs(10), || {
            self.heard("stream ").is_some()
        });
        self.heard("stream ").unwrap().parse().unwrap()
    }

    /// Status and body of a request to the web server.
    pub fn ask(&mut self, path: &str, form: &str) -> String {
        self.answer(&format!("ask {path} {form}"), "answer ")
    }
    pub fn screen(&mut self) -> String {
        self.answer("screen", "screen ")
    }
    pub fn lamps(&mut self) -> String {
        self.answer("lamps", "lamps ")
    }

    fn set_up(&mut self, lever: usize, points: &[(&str, f64)]) {
        for (point, place) in points {
            self.put(lever, *place);
            sleep(250);
            let answer = self.ask("/api/calibrate", &format!("lever={lever}&point={point}"));
            assert_eq!(answer, "200 OK", "calibration of lever {lever}");
        }
    }

    /// The motor has its notch 0 in the middle of the travel, so the neutral position is stored there.
    pub fn neutral_in_middle(&mut self) {
        self.neutral = 0.5;
        sleep(1200); // the sensors are asked for the first time a second after the start
        self.set_up(0, &[("neutral", 0.5)]);
    }

    /// Place of a lever, 0 to 1. The drive lever is in its emergency zone at 0.
    fn put(&mut self, lever: usize, place: f64) {
        let raw = TRAVEL.0 + TRAVEL.2 * place;
        self.tell(&format!("angle {lever} {}", raw.round() as i32 & 4095));
    }

    /// Drive lever, -1 full brake to 1 full power.
    pub fn drive(&mut self, to: f64) {
        // Full service is reached 14.5 % before the end, plus the 1 % that is left at every end.
        let place = if to < 0.0 {
            self.neutral + to * (self.neutral - 0.15)
        } else {
            self.neutral + to * (1.0 - self.neutral)
        };
        self.put(0, place);
    }
    pub fn emergency(&mut self) {
        self.put(0, 0.0);
    }
    /// Brake lever, 0 released to 1 emergency.
    pub fn brake(&mut self, to: f64) {
        self.put(1, to);
    }
    /// Button by its bit in the protocol, for those the scenarios use.
    pub fn press(&mut self, bit: u8, on: bool) {
        let on = u8::from(!matches!(bit, 6..=8) == on);
        let line = match bit {
            0..=2 => format!("contact 0 {bit} {on}"),
            6 => format!("gpio 16 {on}"),
            7 => format!("gpio 10 {on}"),
            8 => format!("gpio 17 {on}"),
            36..=41 => format!("contact 4 {} {on}", bit - 36),
            60..=63 => format!("panel {} {on}", bit - 60),
            _ => panic!("no such button"),
        };
        self.tell(&line);
    }
    /// Turn the menu knob by so many clicks. Returns when the hand has done it.
    pub fn turn(&mut self, clicks: i32) {
        self.answer(&format!("menu {clicks}"), "hand");
    }
    /// Push the menu knob for a moment.
    pub fn push(&mut self) {
        self.answer("push 15", "hand");
    }

    /// Memory of the process in KB.
    pub fn memory(&self) -> u64 {
        memory(self.process.id())
    }

    /// Nothing went wrong that no scenario looks for.
    pub fn check(&mut self) {
        assert!(
            self.process.try_wait().unwrap().is_none(),
            "the firmware crashed"
        );
        let fault = self.heard("fault ");
        assert_eq!(fault, None, "fault in the firmware");
    }
}

pub fn memory(process: u32) -> u64 {
    let _one = crate::START.lock().unwrap();
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &process.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().parse().unwrap()
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.process.kill().ok();
        self.process.wait().ok();
        std::fs::remove_file(&self.flash).ok();
    }
}
