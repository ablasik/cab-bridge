/// Serial port reader thread.
///
/// Reads raw bytes from the Pico, accumulates lines, parses protocol frames,
/// then hands the controls to the MQTT client and the UI.
use std::io::{Read, Write};
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::commands::serial::virtual_desk;
use crate::events::{ControllerStatePayload, Event, Held, SerialConnectionPayload};
use crate::models::{AXIS_MAX, ControllerState, Language, axis_at};
use crate::mqtt;
use crate::serial::clock;
use crate::serial::menu::{Command, PULSE, ScreenMenu};
use crate::serial::protocol::{self, ScreenEvent};
use crate::serial::telemetry::{self, TelemetrySender};
use crate::serial::wifi;
use crate::state::{AppState, Bridge};

/// A controller on a serial port or on Wi-Fi.
pub trait Link: Read + Write + Send {}
impl<T: Read + Write + Send> Link for T {}

/// Spawn serial reader on a dedicated OS thread.
///
/// Returns the cancel flag: set it to `true` to stop the thread gracefully.
/// The thread checks the flag on each read timeout (~100ms worst case).
///
/// # Errors
///
/// Fails when the system does not start the thread.
pub fn spawn(port: Box<dyn Link>, app: Bridge) -> std::io::Result<Arc<AtomicBool>> {
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_flag = Arc::clone(&cancel);

    std::thread::Builder::new()
        .name("serial-reader".into())
        .spawn(move || {
            SerialReader::new(port, app, cancel_flag).run();
        })?;

    Ok(cancel)
}

/// Whether bytes tell what the driver does now, or waited in a buffer.
#[derive(Clone, Copy, PartialEq)]
enum Age {
    Fresh,
    Old,
}

/// Data that comes again after a silence.
struct Resumed {
    since: Instant,
    last: Instant,
    frames: usize,
}

/// How long to count, and how many frames the controller sends at most in that time. A gap starts it over.
struct Window {
    time: Duration,
    most: usize,
    gap: Duration,
}

impl Resumed {
    /// Counts one read. True when no more has come in the window than the controller sends in it. What comes at
    /// its start was sent before it.
    fn count(
        slot: &mut Option<Self>,
        now: Instant,
        frames: usize,
        Window { time, most, gap }: Window,
    ) -> bool {
        /// A burst takes several reads.
        const START: Duration = Duration::from_millis(10);
        slot.take_if(|r| now - r.last > gap);
        let seen = slot.get_or_insert(Self {
            since: now,
            last: now,
            frames: 0,
        });
        seen.last = now;
        let past = now - seen.since;
        if past > START {
            seen.frames += frames;
        }
        if past < time {
            return false;
        }
        let waited = seen.frames > most;
        if waited {
            *slot = None;
        }
        !waited
    }
}

struct SerialReader {
    port: Box<dyn Link>,
    app: Bridge,
    /// The connection was closed on purpose.
    cancel: Arc<AtomicBool>,
    line_buf: String,
    screen: Screen,
    /// When the last frame came, and whether the silence since then was acted on.
    heard: Instant,
    silent: bool,
    resumed: Option<Resumed>,
    /// The same over a longer time, for a link that delivers in bursts.
    steady: Option<Resumed>,
    /// Buttons in the frames that were too old, and until when an emergency brake among them counts as pressed.
    missed: u64,
    missed_until: Option<Instant>,
    /// Counts while the computer sleeps, unlike `Instant`.
    clock: fn() -> Duration,
    /// `Instant::now`, or the made-up time of a test.
    now: fn() -> Instant,
}

/// The language and the profile that things are named in.
#[derive(Default, PartialEq)]
struct Spoken {
    language: Language,
    profile: Option<String>,
}

/// What the desk shows on its screen.
#[derive(Default)]
struct Screen {
    telemetry: TelemetrySender,
    menu: ScreenMenu,
    /// The driver was told that the lever has to go to zero first.
    hold_shown: Option<&'static str>,
    /// Last known switch positions, to announce a change.
    positions: Vec<String>,
    spoken: Spoken,
}

impl Screen {
    /// The lines that are due now.
    fn text(
        &mut self,
        s: &AppState,
        controls: &ControllerState,
        held: Option<Held>,
        now: Instant,
    ) -> String {
        if !self.telemetry.due(now) {
            return String::new();
        }
        let mut lines = vec![format!("$T,{}", s.language)];
        let profile = s.active_profile.as_ref();
        lines.extend(profile.and_then(telemetry::knob_positions));
        lines.extend(profile.map(telemetry::vehicle));
        let mut positions = Vec::new();
        if s.mqtt_connected {
            // While a game runs the desk refuses to change what a lever does.
            lines.push("$S,1".into());
            if let Some(profile) = profile {
                let own = mqtt::own_lamps(s);
                lines.extend(telemetry::lines(profile, &s.simulator_state, own));
                self.menu.follow_buttons(profile, &s.mqtt_sent);
                self.menu.follow_power(profile, &s.given_power);
                let told = &s.simulator_state.gauges;
                self.menu.follow_range(profile, told);
                lines.extend(self.menu.lines(profile));
                positions = telemetry::positions(profile, controls);
            }
        } else {
            lines.extend(telemetry::waiting(&s.game, s.language));
        }
        let mut out = self.telemetry.next(lines, now);
        for text in self.turned(s, positions) {
            out += &announcement(&text);
        }
        let hold = held.map(|held| match (s.language, held) {
            (Language::Polish, Held::Lever) => "Dźwignia na 0, by jechać",
            (Language::English, Held::Lever) => "Lever to 0 to drive again",
            (Language::Polish, Held::Knob) => "Bocznik: gałka na 0",
            (Language::English, Held::Knob) => "Knob to 0 for shunt field",
        });
        if let Some(text) = hold.filter(|_| self.hold_shown != hold) {
            out += &announcement(text);
        }
        self.hold_shown = hold;
        out
    }

    /// The switches that stand somewhere else than the last time.
    fn turned(&mut self, s: &AppState, positions: Vec<String>) -> Vec<String> {
        let spoken = Spoken {
            language: s.language,
            profile: s.active_profile.as_ref().map(|p| p.name.clone()),
        };
        // Another language or profile renames everything: that is not a turned switch.
        let same = spoken == self.spoken && positions.len() == self.positions.len();
        self.spoken = spoken;
        let before = std::mem::replace(&mut self.positions, positions);
        let turned = self.positions.iter();
        turned
            .filter(|p| same && !before.contains(p))
            .cloned()
            .collect()
    }
}

/// A line that the screen shows for a moment.
fn announcement(text: &str) -> String {
    protocol::with_checksum(&format!("$N,{text}"))
}

/// The frame with the stored stops, or the inversion of the profile (physical top → [`AXIS_MAX`]). The controller
/// calibrates its levers itself: only stops that are not evenly spaced are stored here.
fn corrected(s: &mut AppState, frame: &ControllerState) -> ControllerState {
    let mut out = frame.clone();
    let Some(profile) = &s.active_profile else {
        return out;
    };
    for axis in &profile.axes {
        let Some(raw) = frame.axis(axis.index) else {
            // It comes back where it is, not step by step from here: on that way it would seem to pass zero.
            s.stepped_last_step.remove(&axis.index);
            continue;
        };
        let stops = s
            .user_settings
            .calibration_for(&profile.name, axis.index)
            .filter(|stops| {
                axis.is_labelled() && stops.step_thresholds.len() == axis.step_labels.len()
            });
        // `raw` was read at this place, so it is there.
        let Some(place) = out.axes.get_mut(usize::from(axis.index)) else {
            continue;
        };
        *place = if let Some(stops) = stops {
            let last = s.stepped_last_step.get(&axis.index).copied();
            let step = stops.step_at(raw, last);
            s.stepped_last_step.insert(axis.index, step);
            axis_at(axis.place_of(step))
        } else if axis.inverted {
            // Stored stops belong to their labels already, whichever way the lever turns.
            AXIS_MAX - raw
        } else {
            raw
        };
    }
    out
}

impl SerialReader {
    fn new(port: Box<dyn Link>, app: Bridge, cancel: Arc<AtomicBool>) -> Self {
        Self {
            port,
            app,
            cancel,
            line_buf: String::with_capacity(256),
            screen: Screen::default(),
            heard: Instant::now(),
            silent: false,
            resumed: None,
            steady: None,
            missed: 0,
            missed_until: None,
            clock: clock::now,
            now: Instant::now,
        }
    }

    /// Warmup duration: discard all data for this period after connect.
    /// Flushes stale CDC data from the Pico after a crash/kill recovery.
    const WARMUP: Duration = Duration::from_millis(500);
    /// The controller sends 125 frames a second. After this long without one the power goes off.
    const SILENCE: Duration = Duration::from_secs(1);

    fn run(&mut self) {
        let cancel = Arc::clone(&self.cancel);
        let mut buf = [0u8; 512];
        if !self.warmed_up(&cancel, &mut buf) {
            return;
        }

        // Phase 2: normal operation.
        self.read_until_cancelled(&cancel, &mut buf);

        if cancel.load(Ordering::Relaxed) {
            self.power_off(&cancel);
        }
        tracing::info!("Serial reader stopped");
    }

    /// Phase 1: read and discard to flush stale CDC data. False when the port was lost meanwhile.
    fn warmed_up(&mut self, cancel: &AtomicBool, buf: &mut [u8]) -> bool {
        tracing::info!(milliseconds = %Self::WARMUP.as_millis(), "Serial reader warms up");
        if let Err(e) = self.warm_up(cancel, buf) {
            self.read_failed(&e, cancel);
            return false;
        }
        self.line_buf.clear();
        self.heard = (self.now)();
        tracing::info!("Serial reader started");
        true
    }

    fn read_failed(&mut self, e: &std::io::Error, cancel: &AtomicBool) {
        tracing::error!(cause = %e, "Serial read error");
        self.lost(cancel);
    }

    fn warm_up(&mut self, cancel: &AtomicBool, buf: &mut [u8]) -> std::io::Result<()> {
        let warmup_end = (self.now)() + Self::WARMUP;
        while !cancel.load(Ordering::Relaxed) && (self.now)() < warmup_end {
            match self.port.read(buf) {
                Ok(_) => {} // discard
                Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    fn read_until_cancelled(&mut self, cancel: &AtomicBool, buf: &mut [u8]) {
        let mut returned = (self.clock)();
        while !cancel.load(Ordering::Relaxed) {
            let read = self.port.read(buf);
            // A computer that hangs or sleeps is a silence too: what comes now waited in the buffers.
            if (self.clock)().saturating_sub(returned) > Self::SILENCE {
                self.silence(cancel);
                (self.resumed, self.steady) = (None, None);
            }
            returned = (self.clock)();
            if self.take_in(read, buf, cancel).is_break() {
                break;
            }
            if (self.now)() - self.heard > Self::SILENCE {
                self.silence(cancel);
            }
        }
    }

    /// What one read gave. Breaks when the port is lost.
    fn take_in(
        &mut self,
        read: std::io::Result<usize>,
        buf: &[u8],
        cancel: &AtomicBool,
    ) -> ControlFlow<()> {
        match read {
            Ok(n) => {
                let Some(bytes) = buf.get(..n) else {
                    let claim = "the port claims more bytes than it had room for";
                    let e = std::io::Error::new(std::io::ErrorKind::InvalidData, claim);
                    self.read_failed(&e, cancel);
                    return ControlFlow::Break(());
                };
                let age = self.age(bytes);
                self.process_bytes(bytes, age);
            }
            // The link stands still again: what comes next may have waited too.
            Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => self.resumed = None,
            Err(e) => {
                self.read_failed(&e, cancel);
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    }

    fn silence(&mut self, cancel: &AtomicBool) {
        if !self.silent {
            tracing::warn!("Controller is silent, power off");
            self.silent = true;
            (self.resumed, self.steady) = (None, None);
            self.power_off(cancel);
        }
    }

    /// After a silence the buffers give what was done during it. It is not done now: a press could be of any age.
    /// The buffers are empty when no more frames come than the controller sends.
    fn age(&mut self, bytes: &[u8]) -> Age {
        const QUICK: Window = Window {
            time: Duration::from_millis(100),
            // 13, and one more for each button that moves.
            most: 20,
            // Longer between two reads and the app was kept from reading: the count says nothing about what still waits.
            gap: Duration::from_millis(50),
        };
        /// Wi-Fi may never go without such a gap. Then a whole second counts, with 125 frames and some for the buttons.
        const STEADY: Window = Window {
            time: Duration::from_secs(1),
            most: 140,
            // After a longer one what comes now may have waited.
            gap: Duration::from_millis(250),
        };
        if !self.silent {
            return Age::Fresh;
        }
        let now = (self.now)();
        let frames = bytes.split(|b| *b == b'\n').count() - 1;
        // `handle_frame` ends this: a read that decides but holds no whole frame must not start it over.
        let quick = Resumed::count(&mut self.resumed, now, frames, QUICK);
        let steady = Resumed::count(&mut self.steady, now, frames, STEADY);
        if quick || steady {
            Age::Fresh
        } else {
            Age::Old
        }
    }

    fn process_bytes(&mut self, bytes: &[u8], age: Age) {
        self.line_buf.push_str(&String::from_utf8_lossy(bytes));
        // Another device: no line of the controller is this long.
        if self.line_buf.len() > 4096 && !self.line_buf.contains('\n') {
            self.line_buf.clear();
        }

        while let Some(newline_pos) = self.line_buf.find('\n') {
            let line: String = self.line_buf.drain(..=newline_pos).collect();
            let line = line.trim();

            if let Some(key) = protocol::parse_key(line) {
                self.learn_key(key);
                continue; // not for the log on the screen
            }
            if !line.is_empty() {
                self.app.emit(&Event::Raw(protocol::for_the_log(line)));
            }

            match (protocol::parse(line), age) {
                (Some(frame), Age::Old) => {
                    self.missed |= frame.buttons;
                    self.missed_until = None;
                }
                (Some(mut frame), Age::Fresh) => {
                    frame.buttons |= self.late_emergency();
                    self.handle_frame(&frame);
                }
                // What was done on the screen is too old as well.
                (None, Age::Old) => {}
                (None, Age::Fresh) => {
                    if let Some(event) = protocol::parse_screen_event(line) {
                        self.handle_screen(event);
                    }
                }
            }
        }
    }

    /// The desk tells its Wi-Fi password over the cable. What comes over Wi-Fi changes nothing.
    fn learn_key(&self, key: &str) {
        let mut s = self.app.lock();
        let cable = s
            .serial_port
            .as_deref()
            .is_some_and(|p| p != wifi::HOST && virtual_desk(p).is_none());
        if !cable || s.user_settings.desk_key.as_deref() == Some(key) {
            return;
        }
        s.user_settings.desk_key = Some(key.to_owned());
        s.try_save_settings();
    }

    /// An emergency brake pressed in a gap is the one thing that is done late, and long enough for the game to notice.
    fn late_emergency(&mut self) -> u64 {
        if self.missed == 0 {
            return 0;
        }
        let now = (self.now)();
        let until = *self.missed_until.get_or_insert(now + PULSE);
        if now >= until {
            self.missed = 0;
            self.missed_until = None;
            return 0;
        }
        let s = self.app.lock();
        let profile = s.active_profile.as_ref();
        profile.map_or(0, |p| mqtt::emergency(p, self.missed))
    }

    /// The driver used the controller's screen.
    fn handle_screen(&mut self, event: ScreenEvent) {
        let mut s = self.app.lock();
        if self.cancel.load(Ordering::Relaxed) {
            return;
        }
        let Some(profile) = s.active_profile.as_ref().filter(|_| s.mqtt_connected) else {
            return;
        };
        let menu = &mut self.screen.menu;
        menu.follow_range(profile, &s.simulator_state.gauges);
        if let Some(Command { topic, value }) = menu.handle(event, profile, (self.now)()) {
            if mqtt::send_from_screen(&mut s, &topic, value) {
                mqtt::switched_on_screen(&mut s, &topic, value);
                if let Some(off) = self.screen.menu.last_release() {
                    s.screen_releases.insert(topic, off);
                }
            } else {
                self.screen.menu.refused();
            }
        }
    }

    fn handle_frame(&mut self, frame: &ControllerState) {
        let now = (self.now)();
        self.heard = now;
        if std::mem::take(&mut self.silent) {
            (self.resumed, self.steady) = (None, None);
            self.screen.hold_shown = None;
        }
        let mut s = self.app.lock();
        // Under the lock: a disconnect let go of everything, this frame would press it again.
        if self.cancel.load(Ordering::Relaxed) {
            return;
        }
        let state = corrected(&mut s, frame);
        s.controller_state = state.clone();
        mqtt::publish(&mut s, &state);
        if s.mqtt_connected {
            for Command { topic, .. } in self.screen.menu.take_releases(now, &s.game.id) {
                mqtt::release_from_screen(&mut s, &topic);
            }
        } else {
            self.screen.menu.reset();
        }
        let held = mqtt::held(&s, &state);
        let text = self.screen.text(&s, &state, held, now);
        drop(s);

        if !text.is_empty()
            && let Err(e) = self.port.write_all(text.as_bytes())
        {
            tracing::warn!(cause = %e, "Controller does not take screen data");
            self.screen.telemetry.failed(now);
        }
        self.app.emit(&Event::Controller(ControllerStatePayload {
            state,
            raw_axes: frame.axes.clone(),
            held,
        }));
    }

    /// Nobody holds the controls any more.
    fn power_off(&mut self, cancel: &AtomicBool) {
        self.screen.menu.stop_choosing();
        let mut s = self.app.lock();
        // Closed on purpose: that did this already, and a newer connection may own the state by now.
        if !cancel.load(Ordering::Relaxed) {
            mqtt::link_lost(&mut s);
        }
        // Functions pressed on the screen would stay pressed without the next frame.
        let pressed = self
            .screen
            .menu
            .take_releases((self.now)() + Self::SILENCE, &s.game.id);
        for Command { topic, .. } in pressed {
            mqtt::release_from_screen(&mut s, &topic);
        }
    }

    /// Tell the UI which port went away, so it can reconnect.
    fn lost(&mut self, cancel: &AtomicBool) {
        self.power_off(cancel);
        {
            let mut s = self.app.lock();
            // Closed on purpose: a newer connection may own the state by now.
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            s.serial_connected = false;
            s.serial_cancel = None;
            let port = s.serial_port.take();
            // Under the lock, or the news of a newer connection could come first.
            self.app.emit(&Event::Serial(SerialConnectionPayload {
                connected: false,
                port,
            }));
        }
    }
}

#[cfg(test)]
mod recorded;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ControlType, ControllerProfile, ScreenControl};
    use crate::serial::menu::ScreenAction;
    use rumqttc::{Client, MqttOptions, QoS};
    use std::cell::Cell;
    use std::sync::Mutex;

    /// A closed port.
    struct Nothing;
    impl Read for Nothing {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::TimedOut.into())
        }
    }
    impl Write for Nothing {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn reader(state: AppState) -> (SerialReader, Bridge) {
        let app = Bridge::new(state);
        let reader = SerialReader::new(Box::new(Nothing), app.clone(), Arc::default());
        (reader, app)
    }

    /// What the desk hears.
    #[derive(Clone, Default)]
    struct Wire(Arc<Mutex<Vec<u8>>>);
    impl Read for Wire {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::TimedOut.into())
        }
    }
    impl Write for Wire {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_password_comes_over_the_cable_only() {
        let root = std::env::temp_dir().join(format!("cabbridge-key-{}", std::process::id()));
        for (port, learned) in [("COM3", Some("abc".to_owned())), (wifi::HOST, None)] {
            let state = AppState {
                serial_port: Some(port.into()),
                settings_dir: root.clone(),
                ..Default::default()
            };
            let (mut reader, app) = reader(state);
            reader.process_bytes(protocol::with_checksum("$W,abc").as_bytes(), Age::Fresh);
            assert_eq!(app.lock().user_settings.desk_key, learned);
        }
        drop(std::fs::remove_dir_all(&root));
    }

    /// The log is on the screen and in the report.
    #[test]
    fn the_password_is_not_logged_even_when_its_line_is_damaged() {
        let (mut reader, app) = reader(AppState::default());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        app.listen(move |event| {
            if let Event::Raw(line) = event {
                log.lock().unwrap().push(line.clone());
            }
        });
        let whole = protocol::with_checksum("$A,1,2,3|B,0000000000000000");
        reader.process_bytes(whole.as_bytes(), Age::Fresh);
        // The port opens in the middle of a line, and bytes are lost between two lines.
        let damaged = b"$W,secret|C,0000\nsecret|C,0000\n$A,12$ecret|C,0000\n";
        reader.process_bytes(damaged, Age::Fresh);
        let seen = seen.lock().unwrap();
        let hidden = ["??,??????|?,????", "??????|?,????", "??,????????|?,????"];
        assert_eq!(seen[0], whole.trim());
        assert_eq!(seen[1..], hidden);
    }

    /// The desk protects the levers only while it hears of a game.
    #[test]
    fn the_desk_hears_of_a_game_exactly_while_it_runs() {
        for playing in [false, true] {
            let app = Bridge::new(AppState {
                mqtt_connected: playing,
                ..Default::default()
            });
            let wire = Wire::default();
            let port = Box::new(wire.clone());
            let mut reader = SerialReader::new(port, app, Arc::default());
            reader.process_bytes(
                protocol::with_checksum("$A,1,2,3|B,0000000000000000").as_bytes(),
                Age::Fresh,
            );
            let heard = String::from_utf8(wire.0.lock().unwrap().clone()).unwrap();
            assert!(heard.contains("$T,"), "{heard}");
            assert_eq!(heard.contains("$S,1"), playing, "{heard}");
        }
    }

    /// The port is closed while the reader still has a frame in its hands.
    #[test]
    fn a_frame_after_the_disconnect_presses_nothing() {
        let (mut reader, app) = reader(AppState::default());
        let mut horn = |buttons: u64| {
            let frame = format!("$A,1,2,3|B,{buttons:016X}");
            reader.process_bytes(protocol::with_checksum(&frame).as_bytes(), Age::Fresh);
            let buttons = app.lock().controller_state.buttons;
            reader.cancel.store(true, Ordering::Relaxed);
            buttons
        };
        assert_eq!(horn(0), 0);
        assert_eq!(horn(1 << 8), 0);
    }

    /// The lever was in a braking step, then nobody saw it, and now it stands at full power.
    #[test]
    fn stored_stops_do_not_take_a_lever_past_zero_after_a_gap() {
        for json in [
            include_str!("../../../../profiles/br285-desk.json"),
            include_str!("../../../../profiles/elf-desk.json"),
            include_str!("../../../../profiles/traxx-e186-desk.json"),
        ] {
            let profile: ControllerProfile = serde_json::from_str(json).unwrap();
            let drive = profile.axes[0].clone();
            let last = i32::try_from(drive.step_labels.len()).unwrap() - 1;
            let (client, _connection) = Client::new(MqttOptions::new("test", "localhost", 1), 256);
            let mut state = AppState {
                mqtt_client: Some(client),
                mqtt_connected: true,
                ..Default::default()
            };
            let cal = crate::models::AxisCalibration {
                step_thresholds: (0..=last).map(|i| i * 16383 / last).collect(),
                ..Default::default()
            };
            state.user_settings.set_calibration(&profile.name, 0, cal);
            state.active_profile = Some(profile);
            let (mut reader, app) = reader(state);
            let mut lever = |raw: i32| {
                let frame = format!("$A,{raw}{}|B,{:016X}", ",-1".repeat(8), 0);
                reader.process_bytes(protocol::with_checksum(&frame).as_bytes(), Age::Fresh);
                let s = app.lock();
                s.mqtt_sent
                    .get(&drive.mqtt_topic)
                    .is_some_and(|v| drive.has_power(*v))
            };
            let powered = |v: i32| {
                drive.has_power(crate::models::to_game(
                    drive.output_value(f64::from(v) / 16383.0),
                ))
            };
            let (full, brake) = if powered(16383) {
                (16383, 0)
            } else {
                (0, 16383)
            };
            for _ in 0..=last {
                lever(full);
            }
            assert!(lever(full), "{}", drive.name);
            for _ in 0..=last {
                lever(brake);
            }
            mqtt::link_lost(&mut app.lock());
            for _ in 0..=last {
                assert!(!lever(full), "{}", drive.name);
            }
        }
    }

    /// The stops are stored in the order of the labels, so they turn an inverted lever round by themselves.
    #[test]
    fn stored_stops_and_an_inverted_lever_do_not_turn_it_twice() {
        let json = include_str!("../../../../profiles/impuls2-desk.json");
        let mut profile: ControllerProfile = serde_json::from_str(json).unwrap();
        let place = |a: &crate::models::AxisMapping| a.step_labels.len() > 1 && a.neutral.is_none();
        let at = profile.axes.iter().position(place).unwrap();
        profile.axes[at].inverted = true;
        let (index, name) = (profile.axes[at].index, profile.name.clone());
        let last = i32::try_from(profile.axes[at].step_labels.len()).unwrap() - 1;
        let stop = |step: i32| 16383 - step * 16383 / last;
        for stored in [false, true] {
            for step in [0, last] {
                let mut state = AppState {
                    active_profile: Some(profile.clone()),
                    ..Default::default()
                };
                if stored {
                    let cal = crate::models::AxisCalibration {
                        step_thresholds: (0..=last).map(stop).collect(),
                        ..Default::default()
                    };
                    state.user_settings.set_calibration(&name, index, cal);
                }
                let (mut reader, app) = reader(state);
                let mut axes = vec!["0".to_owned(); 9];
                axes[index as usize] = stop(step).to_string();
                let frame = format!("$A,{}|B,{:016X}", axes.join(","), 0);
                reader.process_bytes(protocol::with_checksum(&frame).as_bytes(), Age::Fresh);
                let raw = app.lock().controller_state.axes[index as usize];
                let label = profile.axes[at].compute_display_output(f64::from(raw) / 16383.0);
                assert_eq!(
                    label,
                    profile.axes[at].step_labels[usize::try_from(step).unwrap()]
                );
            }
        }
    }

    thread_local! {
        /// The time of a test goes on only where the script says so: it must not depend on how busy the computer is.
        static PASSED: Cell<Duration> = const { Cell::new(Duration::ZERO) };
        static START: Instant = Instant::now();
        /// How long the computer slept.
        static SLEPT: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    }

    fn made_up_now() -> Instant {
        START.with(|start| *start) + PASSED.get()
    }

    /// Gives each text after its pause, and closes the connection at the end.
    struct Script {
        start: Instant,
        steps: std::vec::IntoIter<(u64, String)>,
        next: Option<(Instant, String)>,
        cancel: Arc<AtomicBool>,
    }
    impl Read for Script {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let from = self.start.max(made_up_now());
            let step = self.next.take().or_else(|| {
                let (pause, text) = self.steps.next()?;
                Some((from + Duration::from_millis(pause), text))
            });
            let Some((at, text)) = step else {
                self.cancel.store(true, Ordering::Relaxed);
                return Err(std::io::ErrorKind::TimedOut.into());
            };
            let wait = at.saturating_duration_since(made_up_now());
            PASSED.set(PASSED.get() + wait.min(Duration::from_millis(100)));
            if wait > Duration::from_millis(100) {
                self.next = Some((at, text));
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            if text == "busy" {
                PASSED.set(PASSED.get() + Duration::from_millis(120));
                return self.read(buf);
            }
            if text == "sleep" {
                SLEPT.set(Duration::from_secs(3600));
                return self.read(buf);
            }
            buf[..text.len()].copy_from_slice(text.as_bytes());
            Ok(text.len())
        }
    }
    impl Write for Script {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn frame(buttons: u64) -> String {
        protocol::with_checksum(&format!("$A,1,2,3|B,{buttons:016X}"))
    }

    /// Frames every 8 ms without a button.
    fn quiet(frames: usize) -> Vec<(u64, String)> {
        vec![(8, frame(0)); frames]
    }

    /// The buttons of a frame the app acted on, and when.
    #[derive(Clone, Copy, Debug)]
    struct Acted {
        at: Instant,
        buttons: u64,
    }

    /// The buttons of every frame the app acted on.
    fn acted_on(steps: Vec<(u64, String)>) -> Vec<u64> {
        acted(steps).iter().map(|a| a.buttons).collect()
    }

    fn acted(steps: Vec<(u64, String)>) -> Vec<Acted> {
        let json = include_str!("../../../../profiles/impuls2-desk.json");
        let (mut reader, app) = reader(AppState {
            active_profile: serde_json::from_str(json).unwrap(),
            ..Default::default()
        });
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen_too = Arc::clone(&seen);
        app.listen(move |event| {
            if let Event::Controller(all) = event {
                let (at, buttons) = (made_up_now(), all.state.buttons);
                seen_too.lock().unwrap().push(Acted { at, buttons });
            }
        });
        SLEPT.set(Duration::ZERO);
        reader.port = Box::new(Script {
            start: made_up_now() + SerialReader::WARMUP + Duration::from_millis(50),
            steps: steps.into_iter(),
            next: None,
            cancel: Arc::clone(&reader.cancel),
        });
        reader.clock = || PASSED.get() + SLEPT.get();
        reader.now = made_up_now;
        reader.run();
        std::mem::take(&mut *seen.lock().unwrap())
    }

    const HORN: u64 = 1 << 8;
    const STOP: u64 = 1 << 9;

    #[test]
    fn a_press_from_before_the_sleep_is_too_old() {
        let mut steps = quiet(3);
        steps.extend([(0, "sleep".into()), (0, frame(HORN)), (0, frame(0))]);
        steps.extend(quiet(30));
        let seen = acted_on(steps);
        assert!(seen.len() > 5 && seen.iter().all(|b| *b == 0), "{seen:?}");
    }

    /// Silence, some frames, and the link stalls again before they count: what comes then waited as well.
    #[test]
    fn a_press_from_a_second_stall_is_too_old() {
        let mut steps = quiet(3);
        steps.push((1200, frame(0)));
        steps.extend(quiet(5));
        steps.extend([(250, frame(HORN)), (0, frame(HORN)), (0, frame(0))]);
        steps.extend(quiet(30));
        let seen = acted_on(steps);
        assert!(seen.len() > 5 && seen.iter().all(|b| *b == 0), "{seen:?}");
    }

    /// The buffers hold a lot and the computer is busy, so even a read of old data takes some milliseconds.
    #[test]
    fn a_press_from_a_slow_backlog_is_too_old() {
        let read = |buttons| (5, frame(buttons).repeat(6));
        let mut steps = quiet(3);
        steps.push((1200, frame(0)));
        steps.extend(vec![read(0); 30]);
        steps.extend([read(HORN), read(0)]);
        steps.extend(quiet(60));
        let seen = acted_on(steps);
        assert!(seen.len() > 5 && seen.iter().all(|b| *b == 0), "{seen:?}");
    }

    /// The app gets no time for a while in the middle of old data, so it has read little of it when it looks again.
    #[test]
    fn a_press_from_a_backlog_that_the_app_was_kept_from_is_too_old() {
        let read = |buttons| (0, frame(buttons).repeat(6));
        let mut steps = quiet(3);
        steps.extend([(1200, frame(0)), read(0), (0, "busy".into()), read(0)]);
        steps.extend([read(HORN), read(0)]);
        steps.extend(quiet(60));
        let seen = acted_on(steps);
        assert!(seen.len() > 5 && seen.iter().all(|b| *b == 0), "{seen:?}");
    }

    /// Wi-Fi with a long way there and back: some frames at once, then a pause.
    #[test]
    fn a_link_that_delivers_in_bursts_comes_back_after_a_silence() {
        let mut steps = quiet(3);
        steps.push((1200, frame(0)));
        steps.extend(vec![(70, frame(0).repeat(8)); 20]);
        steps.extend([(70, frame(HORN)), (70, frame(0))]);
        let seen = acted_on(steps);
        assert!(seen.contains(&HORN), "{seen:?}");
    }

    /// The same with pauses almost as long as the gap that counts as a new silence. A burst is more than one read takes.
    #[test]
    fn even_long_bursts_come_back_after_a_silence() {
        let burst = |pause| {
            [
                (pause, frame(0).repeat(10)),
                (0, frame(0).repeat(10)),
                (0, frame(0).repeat(10)),
            ]
        };
        let mut steps = quiet(3);
        steps.extend(burst(1200));
        for _ in 0..12 {
            steps.extend(burst(240));
        }
        steps.extend([(240, frame(HORN)), (240, frame(0))]);
        let seen = acted_on(steps);
        assert!(seen.contains(&HORN), "{seen:?}");
    }

    /// The emergency brake is the one thing that is done late, for as long as the game needs to notice it.
    #[test]
    fn an_emergency_brake_from_a_gap_is_not_lost() {
        let mut steps = quiet(3);
        steps.push((1200, frame(HORN)));
        steps.extend([(0, frame(HORN | STOP)), (0, frame(0))]);
        steps.extend(quiet(100));
        let seen = acted(steps);
        let pressed = seen.iter().position(|a| a.buttons == STOP).unwrap();
        let after = seen.iter().skip(pressed);
        let released = after.clone().find(|a| a.buttons == 0).unwrap();
        let long = released.at - seen[pressed].at;
        assert!(long > PULSE.mul_f32(0.9), "{long:?} {seen:?}");
        assert!(long < 4 * PULSE, "{long:?} {seen:?}");
        assert_eq!(seen.last().unwrap().buttons, 0);
        assert!(seen.iter().all(|a| a.buttons & HORN == 0), "{seen:?}");
    }

    /// What the driver turned during a silence is not done, so a press after it would take a wrong value.
    #[test]
    fn a_silence_ends_a_choice_on_the_screen() {
        let json = include_str!("../../../../profiles/impuls2-desk.json");
        let profile: ControllerProfile = serde_json::from_str(json).unwrap();
        let choice = |c: &&ScreenControl| c.control_type == ControlType::Choice;
        let slot = profile.visible_controls().position(|c| choice(&c)).unwrap();
        for silent in [false, true] {
            let (client, _connection) = Client::new(MqttOptions::new("test", "127.0.0.1", 1), 99);
            let (mut reader, _app) = reader(AppState {
                active_profile: Some(profile.clone()),
                mqtt_client: Some(client),
                mqtt_connected: true,
                ..Default::default()
            });
            let act = |reader: &mut SerialReader, action| {
                reader.handle_screen(ScreenEvent { slot, action });
            };
            let before = reader.screen.menu.lines(&profile)[slot].clone();
            act(&mut reader, ScreenAction::Edit);
            act(&mut reader, ScreenAction::Turn(1));
            if silent {
                reader.silence(&AtomicBool::new(false));
            }
            act(&mut reader, ScreenAction::Press);
            let after = &reader.screen.menu.lines(&profile)[slot];
            assert_eq!(*after == before, silent, "{after}");
        }
    }

    /// The port is closed while a function chosen on the screen is still pressed.
    #[test]
    fn a_disconnect_lets_go_of_the_screen_function() {
        let json = include_str!("../../../../profiles/impuls2-desk.json");
        let profile: ControllerProfile = serde_json::from_str(json).unwrap();
        let slot = profile
            .visible_controls()
            .position(|c| c.label == "Main switch");
        // Room for three messages, and nobody takes them.
        let (client, _connection) = Client::new(MqttOptions::new("test", "127.0.0.1", 1), 3);
        let (mut reader, _app) = reader(AppState {
            active_profile: Some(profile),
            mqtt_client: Some(client.clone()),
            mqtt_connected: true,
            ..Default::default()
        });
        reader.handle_screen(ScreenEvent {
            slot: slot.unwrap(),
            action: ScreenAction::Press,
        });
        reader.cancel.store(true, Ordering::Relaxed);
        reader.run();
        let room = || client.try_publish("t", QoS::AtMostOnce, false, []).is_ok();
        assert!(room() && !room(), "one press and one release were sent");
    }

    /// Another game is chosen, or the sending is switched off, while a function chosen on the screen is still pressed.
    #[test]
    fn the_old_game_hears_the_release_of_the_screen_function() {
        let json = include_str!("../../../../profiles/impuls2-desk.json");
        let profile: ControllerProfile = serde_json::from_str(json).unwrap();
        let main_switch = |c: &ScreenControl| c.label == "Main switch";
        let slot = profile.visible_controls().position(main_switch).unwrap();
        let control = profile.visible_controls().nth(slot).unwrap();
        let (topic, off) = (control.mqtt_topic.clone(), control.options[0].value);
        let (client, _connection) = Client::new(MqttOptions::new("test", "127.0.0.1", 1), 9);
        let leaving = Arc::new(crate::state::Leaving::default());
        let (mut reader, app) = reader(AppState {
            active_profile: Some(profile),
            mqtt_client: Some(client),
            mqtt_cancel: Some(Arc::clone(&leaving)),
            mqtt_connected: true,
            ..Default::default()
        });
        let last = || {
            mqtt::leave_releases(&app.lock());
            leaving.last().clone()
        };
        let action = ScreenAction::Press;
        reader.handle_screen(ScreenEvent { slot, action });
        assert_eq!(last(), [(topic.clone(), off)].into());

        reader.now = || Instant::now() + PULSE;
        reader.handle_frame(&ControllerState::default());
        assert!(!last().contains_key(&topic), "it was let go of already");
    }

    /// The brake of the screen and the brake lever have one topic. The lever is newer: it stays, also when another game is chosen.
    #[test]
    fn a_release_of_the_screen_does_not_loosen_the_brake_of_the_lever() {
        let json = include_str!("../../../../profiles/elf-desk.json");
        let profile: ControllerProfile = serde_json::from_str(json).unwrap();
        let brake = |c: &ScreenControl| c.label == "Local brake +";
        let slot = profile.visible_controls().position(brake).unwrap();
        let topic = profile.axes.iter().find(|a| a.index == 1).unwrap();
        let topic = topic.mqtt_topic.clone();
        let (client, _connection) = Client::new(MqttOptions::new("test", "127.0.0.1", 1), 99);
        let leaving = Arc::new(crate::state::Leaving::default());
        let (mut reader, app) = reader(AppState {
            active_profile: Some(profile),
            mqtt_client: Some(client),
            mqtt_cancel: Some(Arc::clone(&leaving)),
            mqtt_connected: true,
            ..Default::default()
        });
        let action = ScreenAction::Press;
        reader.handle_screen(ScreenEvent { slot, action });
        assert!(app.lock().screen_releases.contains_key(&topic));

        let mut full = ControllerState::default();
        full.axes[1] = AXIS_MAX;
        reader.handle_frame(&full);
        assert_eq!(app.lock().mqtt_sent.get(&topic), Some(&4.0));
        mqtt::leave_releases(&app.lock());
        assert!(!leaving.last().contains_key(&topic));

        // Room for one message, and it stays free at the end of the pulse.
        let (client, _connection) = Client::new(MqttOptions::new("test", "127.0.0.1", 1), 1);
        app.lock().mqtt_client = Some(client.clone());
        reader.now = || Instant::now() + PULSE;
        reader.handle_frame(&full);
        let free = client.try_publish("t", QoS::AtMostOnce, false, []);
        assert!(free.is_ok(), "the brake was let go of");
    }

    /// The desk goes away before the game is connected again. The release waits for the game.
    #[test]
    fn a_release_of_the_screen_waits_for_the_game() {
        let json = include_str!("../../../../profiles/impuls2-desk.json");
        let profile: ControllerProfile = serde_json::from_str(json).unwrap();
        let main_switch = |c: &ScreenControl| c.label == "Main switch";
        let slot = profile.visible_controls().position(main_switch).unwrap();
        let topic = profile.visible_controls().nth(slot).unwrap();
        let topic = topic.mqtt_topic.clone();
        let (client, _connection) = Client::new(MqttOptions::new("test", "127.0.0.1", 1), 9);
        let (mut reader, app) = reader(AppState {
            active_profile: Some(profile),
            mqtt_client: Some(client),
            mqtt_connected: true,
            ..Default::default()
        });
        let action = ScreenAction::Press;
        reader.handle_screen(ScreenEvent { slot, action });
        app.lock().mqtt_connected = false;
        reader.power_off(&AtomicBool::new(false));
        assert!(app.lock().unsent_releases.contains_key(&topic));
    }

    /// The queue to the game is full. The next press then means the same as this one.
    #[test]
    fn a_press_on_the_screen_that_was_refused_counts_as_never_done() {
        let json = include_str!("../../../../profiles/eu07-desk.json");
        let profile: ControllerProfile = serde_json::from_str(json).unwrap();
        let slot = |kind| {
            let mut controls = profile.visible_controls();
            controls.position(|c| c.control_type == kind).unwrap()
        };
        for (kind, releases) in [
            (ControlType::Toggle, 0),
            (ControlType::Choice, 0),
            (ControlType::Momentary, 1),
        ] {
            let slot = slot(kind);
            let (client, _connection) = Client::new(MqttOptions::new("test", "127.0.0.1", 1), 1);
            let (mut reader, app) = reader(AppState {
                active_profile: Some(profile.clone()),
                mqtt_client: Some(client.clone()),
                mqtt_connected: true,
                ..Default::default()
            });
            let mut shown = || reader.screen.menu.lines(&profile)[slot].clone();
            let before = shown();
            let full = client.try_publish("full", QoS::AtMostOnce, false, []);
            assert!(full.is_ok());
            let press = |reader: &mut SerialReader| {
                for action in [
                    ScreenAction::Edit,
                    ScreenAction::Turn(1),
                    ScreenAction::Press,
                ] {
                    reader.handle_screen(ScreenEvent { slot, action });
                }
                let later = Instant::now() + PULSE;
                reader.screen.menu.take_releases(later, "simrail").len()
            };
            assert_eq!(press(&mut reader), 0, "{kind:?}");
            assert_eq!(reader.screen.menu.lines(&profile)[slot], before, "{kind:?}");
            let (client, _connection) = Client::new(MqttOptions::new("test", "127.0.0.1", 1), 9);
            app.lock().mqtt_client = Some(client);
            assert_eq!(press(&mut reader), releases, "{kind:?}");
            let now = &reader.screen.menu.lines(&profile)[slot];
            assert_eq!(*now == before, kind == ControlType::Momentary, "{now}");
        }
    }

    /// The game told that the vehicle has two shunt positions, and then that it has none.
    #[test]
    fn the_screen_offers_what_the_game_told() {
        let json = include_str!("../../../../profiles/maszyna-eu07-desk.json");
        let profile: ControllerProfile = serde_json::from_str(json).unwrap();
        let shunt = profile
            .visible_controls()
            .position(|c| c.label == "Shunt field");
        let slot = shunt.unwrap();
        let (client, _connection) = Client::new(MqttOptions::new("test", "127.0.0.1", 1), 9);
        let mut state = AppState {
            active_profile: Some(profile),
            mqtt_client: Some(client),
            mqtt_connected: true,
            ..Default::default()
        };
        let high = "lever/secondcontrollerset/high";
        state.simulator_state.gauges.insert(high.into(), 2.0);
        // The shunt field waits for the position of the drive lever.
        state.controller_state.axes = vec![8192];
        let (mut reader, app) = reader(state);
        for action in [
            ScreenAction::Edit,
            ScreenAction::Turn(99),
            ScreenAction::Press,
        ] {
            reader.handle_screen(ScreenEvent { slot, action });
        }
        let mut s = app.lock();
        let mut now = Instant::now();
        for shown in ["2", "?"] {
            let text = reader.screen.text(&s, &s.controller_state, None, now);
            assert!(text.contains(&format!("$M,{slot},e,0,{shown},")), "{text}");
            s.simulator_state.gauges.remove(high);
            now += Duration::from_secs(1);
        }
    }
}
