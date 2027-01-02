//! The state of the desk and the game as the window shows it, and the threads that keep it fresh.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak, mpsc};
use std::time::{Duration, Instant};

use cab_bridge::commands::{controller as desk, game, profile, serial};
use cab_bridge::error::{BridgeError, Result};
use cab_bridge::events::Event;
use cab_bridge::models::{
    ControllerProfile, ControllerState, Game, Language, ProfileSummary, SimulatorState,
};
use cab_bridge::serial::wifi;
use cab_bridge::settings::BridgeMode;
use cab_bridge::state::Bridge;

use crate::auto_connect;
use crate::controller::{Config, Live, Problem, problem};

/// The controller sends 125 frames a second. In a test one frame has to last, however slowly the computer draws.
const SILENCE: Duration = Duration::from_millis(if cfg!(test) { 60_000 } else { 1500 });
/// A desk that was just connected gets this long before it counts as silent.
const FIRST_FRAME: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(100);
/// The network of the desk comes up some seconds after its serial port.
const RETRY: Duration = Duration::from_secs(3);
/// One lost answer is no reason to clear the page.
const MISSES: u32 = 3;
/// Lines kept for the log.
const LOG: usize = 500;
pub const BAUD: u32 = 115_200;

/// A line from the desk.
#[derive(Clone, Debug)]
pub struct LogLine {
    /// When it came.
    pub time: String,
    pub text: String,
    /// How often it came in a row.
    pub times: u64,
}

impl LogLine {
    /// The text with how often it came.
    pub fn shown(&self) -> std::borrow::Cow<'_, str> {
        if self.times == 1 {
            self.text.as_str().into()
        } else {
            format!("{}  ×{}", self.text, self.times).into()
        }
    }
}

/// Whether the desk answers what it is asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Answers {
    #[default]
    Yes,
    Silent,
}

fn answers(answered: bool) -> Answers {
    if answered {
        Answers::Yes
    } else {
        Answers::Silent
    }
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub controller: ControllerState,
    pub drive_held: bool,
    /// The levers before calibration, as the desk reads them.
    pub raw_axes: Vec<i32>,
    pub heard: Option<Instant>,
    pub simulator: SimulatorState,
    /// The open port.
    pub port: Option<String>,
    /// When it was opened.
    pub opened: Option<Instant>,
    /// The driver asked for a connection, and it takes a while over Wi-Fi. Since when.
    pub opening: Option<Instant>,
    pub game: bool,
    /// The chosen game, and all there are.
    pub chosen_game: Game,
    pub games: Vec<Game>,
    /// A lost connection is being looked for.
    pub reconnecting: bool,
    /// Which loss that is: tries for an older one stop.
    pub loss: u64,
    pub config: Option<Config>,
    pub live: Option<Live>,
    pub answers: Answers,
    pub profile: Option<ControllerProfile>,
    pub profiles: Vec<ProfileSummary>,
    /// The last lines from the desk, the newest at the end.
    pub log: VecDeque<LogLine>,
    /// All lines so far, also those that left `log`.
    pub logged: u64,
}

impl View {
    /// Frames come in. An open port alone may be another device.
    pub fn receiving(&self) -> bool {
        self.heard.is_some_and(|at| at.elapsed() < SILENCE)
    }

    /// The port is open and its first frame may still be on the way.
    pub fn waking(&self) -> bool {
        let fresh = self.opened.is_some_and(|at| at.elapsed() < FIRST_FRAME);
        self.port.is_some() && !self.heard_any() && fresh
    }

    /// How long until the desk counts as silent, when nothing comes any more.
    pub fn silent_in(&self) -> Option<Duration> {
        let (since, limit) = if self.receiving() {
            (self.heard, SILENCE)
        } else if self.waking() {
            (self.opened, FIRST_FRAME)
        } else {
            return None;
        };
        since.map(|at| limit.saturating_sub(at.elapsed()))
    }

    pub fn problem(&self) -> Option<Problem> {
        self.port.as_ref()?;
        let silent = self.answers == Answers::Silent;
        problem(self.config.as_ref(), self.live.as_ref(), silent)
    }

    /// The desk that runs in this window.
    pub fn is_virtual(&self) -> bool {
        let port = self.port.as_deref();
        port.and_then(serial::virtual_desk).is_some()
    }

    pub fn wireless(&self) -> bool {
        self.port.as_deref() == Some(wifi::HOST)
    }

    /// The number changes after every loss of the desk.
    pub fn connection(&self) -> u64 {
        self.loss
    }

    /// Whether a frame ever came on the open port.
    pub fn heard_any(&self) -> bool {
        self.heard.is_some()
    }

    /// For the tests: a frame came in just now.
    #[cfg(test)]
    pub fn hear_a_frame(&mut self) {
        self.heard = Some(Instant::now());
    }
}

pub type Job = Box<dyn FnOnce(&Bridge) -> Result + Send>;

/// The bridge with the view of it. Slow work runs on its own thread, the window never waits.
pub struct Link {
    bridge: Bridge,
    view: Arc<Mutex<View>>,
    /// Only the window keeps the worker running, so that everything ends with it.
    jobs: Arc<mpsc::Sender<Job>>,
    problems: mpsc::Receiver<BridgeError>,
    /// The driver connected or disconnected by hand: the automatic connection at the start backs off.
    manual: Arc<AtomicBool>,
}

fn lock(view: &Mutex<View>) -> MutexGuard<'_, View> {
    view.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Link {
    /// `repaint` wakes the window up.
    pub fn new(bridge: Bridge, repaint: impl Fn() + Send + Sync + 'static) -> Self {
        let view = Arc::new(Mutex::new(View {
            chosen_game: game::get_game(&bridge),
            games: game::list_games(&bridge),
            ..Default::default()
        }));
        let repaint = Arc::new(repaint);
        let (jobs, work) = mpsc::channel::<Job>();
        let jobs = Arc::new(jobs);
        let (report, problems) = mpsc::channel();

        let (seen, wake, retry) = (
            Arc::clone(&view),
            Arc::clone(&repaint),
            Arc::downgrade(&jobs),
        );
        bridge.listen(move |event| {
            let shows = changes(&seen, event);
            if take(&seen, event)
                && let Event::Serial(gone) = event
                && let Some(port) = gone.port.clone()
                && let Some(jobs) = retry.upgrade()
            {
                let search = Search {
                    view: Arc::clone(&seen),
                    jobs: (*jobs).clone(),
                    port,
                    loss: lock(&seen).loss,
                };
                search.try_later(1);
            }
            if shows {
                wake();
            }
        });

        let (worker, wake) = (bridge.clone(), Arc::clone(&repaint));
        std::thread::spawn(move || {
            for job in work {
                if let Err(e) = job(&worker) {
                    // Nobody listens once the window is gone.
                    drop(report.send(e));
                }
                wake();
            }
        });
        let (asked, seen, open) = (bridge.clone(), Arc::clone(&view), Arc::downgrade(&jobs));
        // The desk of a test is made up: asking the missing port would wipe it.
        if !cfg!(test) {
            std::thread::spawn(move || poll(&asked, &seen, &open, &*repaint));
        }
        Self {
            bridge,
            view,
            jobs,
            problems,
            manual: Arc::default(),
        }
    }

    pub fn bridge(&self) -> &Bridge {
        &self.bridge
    }

    /// Opens the vehicle and the port of the last time.
    pub fn resume(&self) {
        let view = Arc::clone(&self.view);
        let (manual, jobs) = (Arc::clone(&self.manual), Arc::downgrade(&self.jobs));
        self.run(move |bridge| {
            let profiles = profile::list_profiles(bridge);
            let last = profile::get_last_profile(bridge);
            let known = last.filter(|l| profiles.iter().any(|p| p.name == *l));
            let name = known.or_else(|| match profiles.as_slice() {
                [only] => Some(only.name.clone()),
                _ => None,
            });
            lock(&view).profiles = profiles;
            if let Some(jobs) = jobs.upgrade() {
                for damaged in profile::unreadable_profiles(bridge) {
                    drop(jobs.send(Box::new(|_| Err(damaged))));
                }
            }
            // A vehicle with a fault is no reason to leave the desk alone.
            let vehicle = name.map_or(Ok(()), |name| {
                let active = profile::set_active_profile(&name, bridge)?;
                lock(&view).profile = Some(active);
                Ok(())
            });
            if let Some(last) = serial::get_last_serial(bridge).filter(|l| l.auto_connect) {
                let desk = auto_connect::Real {
                    bridge: bridge.clone(),
                    view: Arc::clone(&view),
                    manual: Arc::clone(&manual),
                    open: Weak::clone(&jobs),
                };
                // Beside the jobs: what the driver does must not wait for it.
                std::thread::spawn(move || {
                    let Err(e) = auto_connect::run(desk, &last.port, last.baud) else {
                        return;
                    };
                    // The window may be gone by now.
                    let Some(jobs) = jobs.upgrade() else { return };
                    // A desk with Wi-Fi may be switched on later.
                    if last.port == wifi::HOST && !e.needs_cable() {
                        let jobs = (*jobs).clone();
                        Search::begin(&view, &manual, jobs, last.port);
                    }
                    drop(jobs.send(Box::new(|_| Err(e))));
                });
            }
            vehicle
        });
    }

    /// Before a manual connect or disconnect: the automatic ones stop.
    pub fn take_over(&self) {
        self.manual.store(true, Ordering::Relaxed);
        lock(&self.view).reconnecting = false;
    }

    pub fn view(&self) -> View {
        lock(&self.view).clone()
    }

    #[cfg(test)]
    pub fn change(&self, change: impl FnOnce(&mut View)) {
        change(&mut lock(&self.view));
    }

    /// What went wrong since the last call.
    pub fn problems(&self) -> impl Iterator<Item = BridgeError> + '_ {
        self.problems.try_iter()
    }

    /// Slow work that can fail runs beside the window. An error shows up in `problems`.
    pub fn run(&self, job: impl FnOnce(&Bridge) -> Result + Send + 'static) {
        // The worker ends only with the window.
        drop(self.jobs.send(Box::new(job)));
    }

    /// The same at once, not behind other work: for what has to stop.
    pub fn run_now(&self, job: impl FnOnce(&Bridge) -> Result + Send + 'static) {
        let (bridge, jobs) = (self.bridge.clone(), Arc::clone(&self.jobs));
        std::thread::spawn(move || {
            if let Err(e) = job(&bridge) {
                // The window may be gone by now.
                drop(jobs.send(Box::new(|_| Err(e))));
            }
        });
    }

    /// A change of the desk's settings, then a fresh read of them: firmware without a revision
    /// tells nothing by itself. `done` is called in any case.
    pub fn change_desk(
        &self,
        change: impl FnOnce(&Bridge) -> Result + Send + 'static,
        done: impl FnOnce() + Send + 'static,
    ) {
        let view = Arc::clone(&self.view);
        self.run(move |bridge| {
            let changed = change(bridge);
            if let Some(config) = parsed::<Config>(desk::controller_config(bridge)) {
                lock(&view).config = Some(config);
            }
            done();
            changed
        });
    }

    pub fn choose_vehicle(&self, name: String) {
        let view = Arc::clone(&self.view);
        self.run(move |bridge| {
            let active = profile::set_active_profile(&name, bridge)?;
            lock(&view).profile = Some(active);
            Ok(())
        });
    }

    /// Another game, with its last vehicle or its only one.
    pub fn choose_game(&self, id: String) {
        let view = Arc::clone(&self.view);
        self.run(move |bridge| {
            let last = game::set_game(&id, bridge)?;
            let profiles = profile::list_profiles(bridge);
            let only = match profiles.as_slice() {
                [only] if last.is_none() => Some(only.name.clone()),
                _ => None,
            };
            // Before the view is locked: the bridge tells its news with its own state locked, and that needs the view.
            let chosen = game::get_game(bridge);
            {
                let mut v = lock(&view);
                (v.chosen_game, v.profile, v.profiles) = (chosen, last, profiles);
            }
            if let Some(name) = only {
                let active = profile::set_active_profile(&name, bridge)?;
                lock(&view).profile = Some(active);
            }
            Ok(())
        });
    }

    /// Drives with a vehicle that was just saved. The window shows it at once: the old one would take the next change.
    pub fn drive_with(&self, saved: ControllerProfile) {
        let name = saved.name.clone();
        lock(&self.view).profile = Some(saved);
        self.choose_vehicle(name);
    }

    pub fn reload_profiles(&self) {
        let view = Arc::clone(&self.view);
        self.run(move |bridge| {
            let profiles = profile::list_profiles(bridge);
            lock(&view).profiles = profiles;
            Ok(())
        });
    }

    /// The names in the vehicles and on the screen of the desk follow the language of the window.
    pub fn set_language(&self, language: Language) {
        let view = Arc::clone(&self.view);
        self.run(move |bridge| {
            profile::set_language(language, bridge);
            let (active, profiles) = (
                profile::get_active_profile(bridge),
                profile::list_profiles(bridge),
            );
            let mut v = lock(&view);
            (v.profile, v.profiles) = (active, profiles);
            Ok(())
        });
    }

    /// Takes the only desk that is plugged in, or the port used last time. False when there is none.
    pub fn connect(&self) -> bool {
        self.take_over();
        let last = serial::get_last_serial(&self.bridge).map(|l| l.port);
        let last = last.filter(|p| there(p));
        let Some(port) = serial::find_controller().or(last) else {
            return false;
        };
        lock(&self.view).opening = Some(Instant::now());
        let view = Arc::clone(&self.view);
        self.run(move |bridge| {
            let done = serial::serial_connect(port, BAUD, bridge);
            lock(&view).opening = None;
            done
        });
        true
    }

    pub fn disconnect(&self) {
        self.take_over();
        self.run(|bridge| {
            serial::serial_disconnect(bridge);
            Ok(())
        });
    }

    /// It waits for nothing, so the switch in the window moves at once.
    pub fn set_bridge_mode(&self, mode: BridgeMode) {
        cab_bridge::commands::bridge::set_bridge_mode(mode, &self.bridge);
    }
}

pub fn there(port: &str) -> bool {
    port == wifi::HOST
        || serial::virtual_desk(port).is_some()
        || serial::list_serial_ports().is_ok_and(|all| all.iter().any(|p| p == port))
}

/// Whether the window looks different after it. The desk sends 125 frames a second, most of them alike, and the poll
/// repaints often enough for the log and for a desk that went quiet.
fn changes(view: &Mutex<View>, event: &Event) -> bool {
    let v = lock(view);
    match event {
        Event::Raw(_) => false,
        Event::Controller(new) => {
            let now = (&new.state.axes, new.state.buttons, &new.raw_axes);
            let before = (&v.controller.axes, v.controller.buttons, &v.raw_axes);
            !v.receiving() || now != before || new.drive_held != v.drive_held
        }
        Event::Simulator(_) | Event::Mqtt(_) | Event::Serial(_) => true,
    }
}

/// Puts an event into the view. True when a port went away by itself.
fn take(view: &Mutex<View>, event: &Event) -> bool {
    let mut v = lock(view);
    match event {
        // The reader may have had this one in its hands when the port was closed.
        Event::Controller(_) if v.port.is_none() => {}
        Event::Controller(frame) => {
            v.heard = Some(Instant::now());
            v.controller = frame.state.clone();
            v.drive_held = frame.drive_held;
            v.raw_axes.clone_from(&frame.raw_axes);
        }
        Event::Simulator(state) => v.simulator = state.clone(),
        Event::Mqtt(connected) => v.game = *connected,
        Event::Raw(line) => {
            v.logged += 1;
            // The desk says the same 125 times a second while nobody touches it.
            if let Some(last) = v.log.back_mut().filter(|last| last.text == *line) {
                last.times += 1;
                return false;
            }
            if v.log.len() == LOG {
                v.log.pop_front();
            }
            let now = jiff::ZonedDateTime::now().strftime("%H:%M:%S%.3f");
            v.log.push_back(LogLine {
                time: now.to_string(),
                text: line.clone(),
                times: 1,
            });
        }
        Event::Serial(link) => {
            v.port = link.port.clone().filter(|_| link.connected);
            v.opened = link.connected.then(Instant::now);
            if !link.connected {
                (v.controller, v.heard) = Default::default();
                v.raw_axes.clear();
                (v.config, v.live, v.answers) = Default::default();
                v.reconnecting = link.port.is_some();
                v.loss += 1;
                return v.reconnecting;
            }
            v.reconnecting = false;
        }
    }
    false
}

/// How long until a lost port is tried again.
const AGAIN: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 2 });

/// Looks for a lost port until it is back: a cable may be out for long, and a router restart takes minutes. A port that is
/// there and does not open is tried three times.
struct Search {
    view: Arc<Mutex<View>>,
    jobs: mpsc::Sender<Job>,
    port: String,
    loss: u64,
}

impl Search {
    /// For a desk that was not there at the start, unless the driver has done something by hand.
    fn begin(view: &Arc<Mutex<View>>, manual: &AtomicBool, jobs: mpsc::Sender<Job>, port: String) {
        let loss = {
            let mut v = lock(view);
            // Asked under the lock: `take_over` sets it before it ends a search.
            if manual.load(Ordering::Relaxed) || v.port.is_some() {
                return;
            }
            v.reconnecting = true;
            v.loss
        };
        let view = Arc::clone(view);
        Self {
            view,
            jobs,
            port,
            loss,
        }
        .try_later(1);
    }

    /// It waits beside the jobs: what the driver does in the meantime must not stand behind it.
    fn try_later(self, attempt: u32) {
        std::thread::spawn(move || {
            std::thread::sleep(AGAIN);
            let jobs = self.jobs.clone();
            // The window may have closed while this waited.
            drop(jobs.send(Box::new(move |bridge| {
                // Opening a Wi-Fi desk that is off takes seconds, so not here either.
                let bridge = bridge.clone();
                std::thread::spawn(move || {
                    let jobs = self.jobs.clone();
                    if let Err(e) = self.try_now(&bridge, attempt) {
                        drop(jobs.send(Box::new(|_| Err(e))));
                    }
                });
                Ok(())
            })));
        });
    }

    /// Stopped, connected by hand, or lost once more, which has a search of its own.
    fn over(&self) -> bool {
        let v = lock(&self.view);
        !v.reconnecting || v.loss != self.loss
    }

    fn try_now(self, bridge: &Bridge, attempt: u32) -> Result {
        if self.over() {
            return Ok(());
        }
        let refused =
            match serial::serial_reconnect(self.port.clone(), BAUD, bridge, || !self.over()) {
                Ok(()) => return Ok(()),
                Err(e) if e.needs_cable() => e,
                Err(e)
                    if attempt < 3
                        || self.port == wifi::HOST
                        || matches!(e, BridgeError::NoPort(_)) =>
                {
                    self.try_later(attempt + 1);
                    return Ok(());
                }
                Err(e) => BridgeError::NotReconnected(Box::new(e)),
            };
        if !self.over() {
            lock(&self.view).reconnecting = false;
        }
        Err(refused)
    }
}

/// Asks the desk for its settings and sensors, as long as the window has its link and with it the jobs.
fn poll(
    bridge: &Bridge,
    view: &Mutex<View>,
    open: &Weak<mpsc::Sender<Job>>,
    repaint: &(dyn Fn() + Send + Sync),
) {
    let mut missed = 0;
    loop {
        std::thread::sleep(POLL);
        if open.strong_count() == 0 {
            return;
        }
        let (port, known) = {
            let v = lock(view);
            (v.port.clone(), v.config.as_ref().map(|c| c.revision))
        };
        if port.is_none() {
            missed = 0;
            continue;
        }
        let live = known
            .is_some()
            .then(|| parsed::<Live>(desk::controller_state(bridge)));
        // Something was changed on the screen or the page of the desk.
        let stale = match (&live, known) {
            (Some(Some(live)), Some(revision)) => live.revision != revision,
            (Some(None), _) => false,
            _ => true,
        };
        let config = stale.then(|| parsed::<Config>(desk::controller_config(bridge)));
        let mut v = lock(view);
        if v.port != port {
            continue;
        }
        if let Some(live) = live {
            missed = if live.is_some() { 0 } else { missed + 1 };
            if live.is_some() || missed >= MISSES {
                // A desk that went quiet is a problem, not a desk without one.
                v.answers = answers(live.is_some());
                v.live = live;
            }
        }
        let silent = matches!(config, Some(None));
        if let Some(config) = config {
            v.answers = answers(config.is_some());
            v.config = config.or_else(|| v.config.take());
        }
        drop(v);
        repaint();
        if silent {
            std::thread::sleep(RETRY);
        }
    }
}

fn parsed<T: serde::de::DeserializeOwned>(answer: Result<serde_json::Value>) -> Option<T> {
    let parsed = answer.and_then(|a| serde_json::from_value(a).map_err(BridgeError::Answer));
    parsed
        .inspect_err(
            |e| tracing::warn!(cause = %e.full(), "The settings of the desk were not read"),
        )
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cab_bridge::events::SerialConnectionPayload;

    #[test]
    fn a_dropped_link_lets_its_threads_and_its_window_go() {
        let window = Arc::new(());
        let held = Arc::clone(&window);
        let link = Link::new(
            Bridge::new(cab_bridge::state::AppState::default()),
            move || {
                let _ = &held;
            },
        );
        // The thread that a window has and a test has not.
        let (bridge, view) = (link.bridge.clone(), Arc::clone(&link.view));
        let open = Arc::downgrade(&link.jobs);
        std::thread::spawn(move || poll(&bridge, &view, &open, &|| {}));
        drop(link);
        let since = Instant::now();
        while Arc::strong_count(&window) > 1 && since.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(Arc::strong_count(&window), 1);
    }

    /// The news of the game comes with the bridge locked and needs the view. Whoever holds the view must not wait for the bridge.
    #[test]
    fn choosing_a_game_does_not_block_the_news_of_the_bridge() {
        let folder = std::env::temp_dir().join(format!("cabbridge-games-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let bridge = Bridge::new(cab_bridge::state::AppState {
            settings_dir: folder.clone(),
            bridge_mode: cab_bridge::settings::BridgeMode::Disabled,
            ..Default::default()
        });
        let link = Link::new(bridge.clone(), || {});
        let (done, wait) = mpsc::channel();
        let over = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&over);
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let state = bridge.lock();
                bridge.emit(&Event::Mqtt(true));
                drop(state);
                // The worker needs the bridge too, and a mutex is not fair.
                std::thread::yield_now();
            }
        });
        for _ in 0..50 {
            link.choose_game("simrail".into());
        }
        link.run(move |_| {
            done.send(()).unwrap();
            Ok(())
        });
        // Only a test that fails waits that long.
        let chosen = wait.recv_timeout(Duration::from_secs(60));
        over.store(true, Ordering::Relaxed);
        drop(std::fs::remove_dir_all(folder));
        assert!(
            chosen.is_ok(),
            "the window and the bridge wait for each other"
        );
    }

    #[test]
    fn a_late_frame_does_not_bring_a_closed_desk_back() {
        let view = Mutex::new(View::default());
        let frame = || {
            let state = ControllerState {
                buttons: 1,
                ..Default::default()
            };
            Event::Controller(cab_bridge::events::ControllerStatePayload {
                state,
                raw_axes: Vec::new(),
                drive_held: false,
            })
        };
        let link = |connected: bool| {
            let port = connected.then(|| "COM3".to_owned());
            Event::Serial(SerialConnectionPayload { connected, port })
        };
        for event in [link(true), frame()] {
            take(&view, &event);
        }
        assert!(lock(&view).receiving());
        for event in [link(false), frame()] {
            take(&view, &event);
        }
        assert!(!lock(&view).heard_any() && lock(&view).controller.buttons == 0);
    }

    /// Else the next change would start from the old vehicle, and its save would undo this one.
    #[test]
    fn a_saved_vehicle_shows_while_other_work_runs() {
        let link = Link::new(Bridge::new(cab_bridge::state::AppState::default()), || {});
        let (go, wait) = mpsc::channel::<()>();
        link.run(move |_| {
            // It ends when the test drops the other side.
            wait.recv().or(Ok(()))
        });
        let json = include_str!("../../../profiles/impuls2-desk.json");
        link.drive_with(serde_json::from_str(json).unwrap());
        assert!(link.view().profile.is_some());
        drop(go);
    }

    /// Without a word the original would take its place, or the vehicle would be gone.
    #[test]
    fn the_start_names_an_own_vehicle_that_cannot_be_read() {
        let user = std::env::temp_dir().join(format!("cabbridge-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&user).unwrap();
        let damaged = user.join("impuls2.json");
        std::fs::write(&damaged, "{").unwrap();
        for other in ["._impuls2.json", "_template.json", "notes.txt"] {
            std::fs::write(user.join(other), "{").unwrap();
        }
        let link = Link::new(
            Bridge::new(cab_bridge::state::AppState {
                profile_dirs: cab_bridge::profile::ProfileDirs {
                    user: user.clone(),
                    ..Default::default()
                },
                ..Default::default()
            }),
            || {},
        );
        link.resume();
        let said = link.problems.recv_timeout(Duration::from_secs(5));
        assert!(matches!(said, Ok(BridgeError::DamagedVehicle { path, .. }) if path == damaged));
        assert_eq!(profile::unreadable_profiles(link.bridge()).len(), 1);
        std::fs::remove_dir_all(&user).unwrap();
    }

    /// A lost Wi-Fi is looked for without an end, and what the driver does goes on.
    #[test]
    fn a_lost_desk_does_not_hold_up_other_work() {
        let link = Link::new(Bridge::new(cab_bridge::state::AppState::default()), || {});
        let lost = SerialConnectionPayload {
            connected: false,
            port: Some("no such port".into()),
        };
        assert!(take(&link.view, &Event::Serial(lost)));
        let search = |loss| Search {
            view: Arc::clone(&link.view),
            jobs: (*link.jobs).clone(),
            port: "no such port".into(),
            loss,
        };
        // The connection at the start leaves it to this search.
        let start = auto_connect::Real {
            bridge: link.bridge.clone(),
            view: Arc::clone(&link.view),
            manual: Arc::clone(&link.manual),
            open: Arc::downgrade(&link.jobs),
        };
        assert!(auto_connect::Desk::taken_over(&start));
        // The search for an older loss ends at once and leaves the new one alone.
        assert!(search(0).try_now(&link.bridge, 3).is_ok());
        assert!(lock(&link.view).reconnecting);
        // A port that is gone may come back, whatever the attempt.
        assert!(search(1).try_now(&link.bridge, 3).is_ok());
        assert!(lock(&link.view).reconnecting);
        let (done, wait) = mpsc::channel();
        link.run(move |_| {
            done.send(()).unwrap();
            Ok(())
        });
        assert!(wait.recv_timeout(Duration::from_secs(1)).is_ok());
        // Stop ends the search, and the next start still connects by itself.
        link.bridge.lock().user_settings.auto_connect = true;
        link.take_over();
        assert!(search(1).over());
        assert!(link.bridge.lock().user_settings.auto_connect);
    }

    /// Nothing listens there: the port is known, but does not open.
    #[test]
    fn the_third_refusal_ends_the_search_and_says_so() {
        let link = Link::new(Bridge::new(cab_bridge::state::AppState::default()), || {});
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = closed.local_addr().unwrap().to_string();
        drop(closed);
        Search::begin(&link.view, &link.manual, (*link.jobs).clone(), port.clone());
        let said = link.problems.recv_timeout(Duration::from_secs(5));
        assert!(matches!(said, Ok(BridgeError::NotReconnected(_))));
        assert!(!lock(&link.view).reconnecting);
        // After a manual action nothing is looked for.
        link.take_over();
        Search::begin(&link.view, &link.manual, (*link.jobs).clone(), port);
        assert!(!lock(&link.view).reconnecting);
    }

    /// A resting desk would push every press out of the log within seconds.
    #[test]
    fn a_line_that_repeats_is_kept_once() {
        let view = Mutex::new(View::default());
        for line in ["a", "a", "a", "b", "a"] {
            take(&view, &Event::Raw(line.into()));
        }
        let v = lock(&view);
        let shown: Vec<_> = v.log.iter().map(LogLine::shown).collect();
        assert_eq!(shown, ["a  ×3", "b", "a"]);
        assert_eq!(v.logged, 5);
    }
}
