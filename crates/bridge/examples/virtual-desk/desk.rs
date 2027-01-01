//! The desk: a process with the real firmware (crates/simulator), and the hands of the driver.
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::wait;

/// Travel of both levers in degrees from the first end, and the place of neutral on the drive lever.
pub const FIRST_END: f64 = -44.3;
const TRAVEL: f64 = -2.0 * FIRST_END;
const NEUTRAL: f64 = 0.5;
/// The brake lever is the first module on the right.
const MODULES: [usize; 2] = [0, 4];
/// A turn of the lever in counts of its encoder, the count at its mark, and the degrees where the mark is. Each lever has only one in its travel.
const COUNTS: f64 = 16000.0;
const CENTER: f64 = 8192.0;
const MARK: [f64; 2] = [10.0, -35.0];

fn file(name: &str) -> PathBuf {
    let dir = std::env::var("VIRTUAL_DESK").expect("start this with cargo tool virtual-desk");
    PathBuf::from(dir).join(name)
}

/// The cable to the desk. Windows has no serial port without a driver, so it is a socket there.
#[cfg(unix)]
pub type UsbPort = serialport::TTYPort;
#[cfg(windows)]
pub type UsbPort = std::net::TcpStream;

pub struct Desk {
    process: Child,
    panel: bool,
    lines: Arc<Mutex<Vec<String>>>,
    flash: PathBuf,
    /// Where the hand put each lever, in degrees.
    target: [f64; 2],
}

/// Flash of a desk with calibrated levers, English texts and Wi-Fi.
static READY: OnceLock<Vec<u8>> = OnceLock::new();

/// Set a new desk up the way the owner does: CabBridge and the web page use the same requests.
pub fn prepare() {
    let mut desk = Desk::fresh();
    desk.tell("angle 0 2000"); // no detail of the desk may depend on where the levers are at the first start
    desk.wait_levers(4);
    desk.set_up(0, &[("low", 0.0), ("high", 1.0)]);
    desk.set_up(1, &[("low", 0.0), ("high", 1.0)]);
    assert!(
        desk.ask("/wifi/join", "ssid=home&pass=12345678")
            .starts_with("200")
    );
    wait("stored Wi-Fi", Duration::from_secs(5), || {
        desk.ask("/api/config", "").contains("\"ssid\":\"home\"")
    });
    // A readable encoder alone does not mean that haptic feedback is available.
    let state = desk.ask("/api/state", "");
    assert_eq!(
        state.matches(r#""motor":3,"fault":0"#).count(),
        MODULES.len(),
        "{state}"
    );
    READY.set(std::fs::read(&desk.flash).unwrap()).unwrap();
}

impl Desk {
    pub fn new() -> Self {
        Self::with_flash(READY.get().unwrap(), 0, false)
    }

    /// `clock` is the first value of `millis()`.
    pub fn with_clock(clock: u32) -> Self {
        Self::with_flash(READY.get().unwrap(), clock, false)
    }

    /// The button panel without a desk, at its first start.
    pub fn panel() -> Self {
        Self::with_flash(&[], 0, true)
    }

    /// A desk at its first start, with nothing calibrated.
    pub fn fresh() -> Self {
        Self::with_flash(&[], 0, false)
    }

    fn with_flash(content: &[u8], clock: u32, panel: bool) -> Self {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let flash = file(&format!("flash-{}-{number}.bin", std::process::id()));
        // Usually there is none.
        drop(std::fs::remove_file(&flash));
        if !content.is_empty() {
            std::fs::write(&flash, content).unwrap();
        }
        let mut desk = Self {
            process: Self::start(&flash, clock, panel),
            panel,
            lines: Arc::default(),
            flash,
            target: [0.0; 2],
        };
        desk.listen();
        desk
    }

    fn start(flash: &PathBuf, clock: u32, panel: bool) -> Child {
        let mut command =
            Command::new(file("firmware").with_extension(std::env::consts::EXE_EXTENSION));
        command
            .arg(flash)
            .arg(clock.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if panel {
            command.env("VIRTUAL_PANEL", "1");
        }
        let _one = crate::START.lock().unwrap();
        command.spawn().unwrap()
    }

    fn listen(&mut self) {
        let (out, lines) = (self.process.stdout.take().unwrap(), Arc::clone(&self.lines));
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
        assert_eq!(self.heard("fault "), None, "fault in the firmware");
        self.lines.lock().unwrap().clear();
        self.process = Self::start(&self.flash, 0, self.panel);
        self.listen();
        if !self.panel {
            self.wait_levers(1);
        }
    }

    pub fn tell(&mut self, line: &str) {
        crate::trace::add(format!("hand: {line}"));
        assert!(
            writeln!(self.process.stdin.as_mut().unwrap(), "{line}").is_ok(),
            "the firmware ended: {}",
            self.process.wait().unwrap()
        );
    }

    /// The newest line that starts with `word`.
    fn heard(&self, word: &str) -> Option<String> {
        let lines = self.lines.lock().unwrap();
        lines
            .iter()
            .rev()
            .find_map(|l| l.strip_prefix(word))
            .map(|l| l.trim_start().to_owned())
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
    /// Opens it the way a program on the PC does. Reading waits this long.
    pub fn open_usb(&self, wait: Duration) -> UsbPort {
        #[cfg(unix)]
        return serialport::new(self.usb(), 0)
            .timeout(wait)
            .open_native()
            .unwrap();
        #[cfg(windows)]
        {
            use socket2::{Domain, Socket, Type};
            let socket = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
            socket.set_recv_buffer_size(1024).unwrap();
            socket.set_send_buffer_size(4096).unwrap();
            let place: std::net::SocketAddr = self.usb().parse().unwrap();
            socket.connect(&place.into()).unwrap();
            socket.set_tcp_nodelay(true).unwrap();
            socket.set_read_timeout(Some(wait)).unwrap();
            socket
                .set_write_timeout(Some(Duration::from_millis(100)))
                .unwrap();
            socket.into()
        }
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

    /// What the motor of each lever is asked for in mA. None: it is switched off.
    pub fn force(&mut self) -> [Option<u32>; 2] {
        let answer = self.answer("force", "force ");
        let all: Vec<i32> = answer.split(' ').map(|n| n.parse().unwrap()).collect();
        [0, 1].map(|i| u32::try_from(all[i]).ok())
    }

    /// Pitch of the buzzer in Hz, 0 when it is silent, and the thousandths of the time its pin is high.
    pub fn buzzer(&mut self) -> (u32, u32) {
        let answer = self.answer("buzzer", "buzzer ");
        let (hz, on) = answer.split_once(' ').unwrap();
        (hz.parse().unwrap(), on.trim().parse().unwrap())
    }

    /// Until both levers have found their zero and have this status: 1 in use, 4 without a range.
    pub fn wait_levers(&mut self, status: u8) {
        let status = format!("\"status\":{status}");
        wait("levers", Duration::from_secs(20), || {
            self.ask("/api/state", "").matches(&status).count() == 2
        });
    }

    /// Until a lever has been where the hand put it for a quarter of a second, however long a busy computer needs for that.
    pub fn settle(&mut self, lever: usize) {
        let target = CENTER + (self.target[lever] - MARK[lever]) * COUNTS / 360.0;
        let mut away = Instant::now();
        wait("lever at its place", Duration::from_secs(20), || {
            let reply = self.ask("/api/state", "");
            let state: serde_json::Value =
                serde_json::from_str(reply.split_once(' ').unwrap().1).unwrap();
            let raw = state["levers"][lever]["raw"].as_f64().unwrap();
            if (raw - target).abs() > 40.0 {
                away = Instant::now();
            }
            away.elapsed() > Duration::from_millis(250)
        });
    }

    fn set_up(&mut self, lever: usize, points: &[(&str, f64)]) {
        for (point, place) in points {
            self.put(lever, *place);
            self.settle(lever);
            let answer = self.ask("/api/calibrate", &format!("lever={lever}&point={point}"));
            assert_eq!(answer, "200 OK", "calibration of lever {lever}");
        }
    }

    /// Place of a lever, 0 to 1. The drive lever is in its emergency zone at 0.
    fn put(&mut self, lever: usize, place: f64) {
        self.angle(lever, FIRST_END + TRAVEL * place);
    }

    pub fn angle(&mut self, lever: usize, degrees: f64) {
        self.target[lever] = degrees;
        self.tell(&format!(
            "angle {} {}",
            MODULES[lever],
            (degrees * 100.0).round()
        ));
    }

    /// Drive lever, -1 full brake to 1 full power.
    pub fn drive(&mut self, to: f64) {
        // Full service is reached 14.5 % before the end, plus the 1 % that is left at every end.
        let place = if to < 0.0 {
            NEUTRAL + to * (NEUTRAL - 0.15)
        } else {
            NEUTRAL + to * (1.0 - NEUTRAL)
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
        let on = u8::from(on);
        // Contacts of the panel by their pin: GPA0 to GPA7, then GPB0 to GPB7.
        let line = match bit {
            0..=2 => format!("contact 0 {bit} {on}"),
            6 => format!("panel 1 {on}"),
            7 => format!("panel 13 {on}"),
            8 => format!("panel 0 {on}"),
            36..=38 => format!("contact 4 {} {on}", bit - 36),
            60..=61 => format!("panel {} {on}", bit - 60 + 5),
            62..=63 => format!("panel {} {on}", bit - 62 + 8),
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
        self.answer("push 11", "hand");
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
    if cfg!(windows) {
        // "firmware.exe","1234","Console","1","3,696 K", and the numbers as the country writes them.
        let out = Command::new("tasklist")
            .args(["/nh", "/fo", "csv", "/fi", &format!("PID eq {process}")])
            .output()
            .unwrap();
        let line = String::from_utf8_lossy(&out.stdout);
        let size = line.trim().rsplit("\",\"").next().unwrap();
        let digits: String = size.chars().filter(char::is_ascii_digit).collect();
        return digits.parse().unwrap();
    }
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &process.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().parse().unwrap()
}

impl Drop for Desk {
    fn drop(&mut self) {
        let fault = self.heard("fault ");
        // The firmware may have ended already, and a failed clean-up changes no result.
        drop(self.process.kill());
        drop(self.process.wait());
        drop(std::fs::remove_file(&self.flash));
        // Whatever the scenario itself looked at. A second panic would end the whole run.
        assert!(
            std::thread::panicking() || fault.is_none(),
            "fault in the firmware: {fault:?}"
        );
    }
}
