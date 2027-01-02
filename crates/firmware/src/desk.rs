//! What the screen, the settings page and the button of the panel share. Runs on core 0.

use crate::config::{Config, LEVERS, Layout};
use crate::hardware::panel;
use crate::health::{LoopWatch, SystemHealth};
use crate::lever::{CalPoint, LeverConfig, LeverSweep};
use crate::network::{Outbox, Stream, Wifi};
use crate::platform::{Platform, Slot};
use crate::settings;
use crate::shared::{Exchange, Shared, Situation};
use crate::state::{InputState, LeverStatus};
use crate::telemetry::Telemetry;
use crate::time::{Duration, Instant, Rhythm, millis, seconds, since};

/// Version of the firmware. The app looks here for what it was made for.
pub const VERSION: &str = "3.3.0";

/// Why a point of a lever was not stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationError {
    Sensor,
    NoManualNeutral,
    MissingStops,
    NeutralAtStop,
    Travel,
    /// The flash refused it.
    NotStored,
}

/// How the desk starts again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Firmware,
    /// As a USB drive, for an update.
    UsbDrive,
}

/// Connections to `CabBridge` at the other end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Links {
    pub cable: bool,
    pub stream: bool,
}

impl Links {
    /// The one that counts, as the driver knows it.
    pub const fn name(self) -> Option<&'static str> {
        if self.stream {
            Some("Wi-Fi")
        } else if self.cable {
            Some("USB")
        } else {
            None
        }
    }

    pub const fn any(self) -> bool {
        self.cable || self.stream
    }
}

#[derive(Debug, Clone, Copy)]
struct Sweep {
    began: Instant,
    levers: [Option<LeverSweep>; LEVERS],
}

#[derive(Debug, Clone, Copy)]
struct Planned {
    start: Start,
    at: Instant,
}

/// The calibration button of the panel.
#[derive(Debug, Clone, Copy, Default)]
struct PanelButton {
    since: Option<Instant>,
    /// One sweep for one push: a stuck button must not write the flash for ever.
    used: bool,
}

pub struct Desk<P> {
    pub platform: P,
    pub config: Config,
    pub telemetry: Telemetry,
    pub wifi: Wifi,
    pub stream: Stream,
    pub outbox: Outbox,
    pub notes: Notes,
}

/// What only this module needs.
pub struct Notes {
    /// Counts the saves from another number at every start, so an open web page notices settings changed elsewhere.
    revision: u32,
    /// The copy of the settings in use.
    newest: Slot,
    saves: u32,
    sweep: Option<Sweep>,
    button: PanelButton,
    planned: Option<Planned>,
    rounds: LoopWatch,
    last: Option<Instant>,
    lamp: bool,
    joined: bool,
    looks: Rhythm,
}

/// The settings in the flash.
struct Loaded {
    config: Config,
    slot: Slot,
    count: u32,
    known: bool,
}

fn load(platform: &impl Platform) -> Option<Loaded> {
    let mut best: Option<Loaded> = None;
    for slot in Slot::BOTH {
        let Some(stored) = settings::read(&platform.load(slot)) else {
            continue;
        };
        // The count may start again at 0.
        let newer = |old: &Loaded| stored.count.wrapping_sub(old.count).cast_signed() >= 0;
        if best.as_ref().is_none_or(newer) {
            best = Some(Loaded {
                config: stored.config,
                slot,
                count: stored.count,
                known: stored.known,
            });
        }
    }
    best
}

impl<P: Platform> Desk<P> {
    /// The two layouts use the same pins in opposite directions, so the board itself decides: `on_main_board` is what
    /// `chips::find_desk` said.
    pub fn new(mut platform: P, on_main_board: bool) -> Self {
        let loaded = load(&platform);
        let (slot, count) = loaded
            .as_ref()
            .map_or((Slot::First, 0), |loaded| (loaded.slot, loaded.count));
        let layout = if on_main_board {
            Layout::Platform
        } else {
            Layout::Panel
        };
        let config = loaded.map_or_else(
            || Config::new(layout),
            |loaded| {
                let config = loaded.config;
                let wrong = on_main_board && config.layout != Layout::Platform;
                if loaded.known && config.problem().is_none() && !wrong {
                    config
                } else {
                    config.repaired(layout)
                }
            },
        );
        let revision = platform.random() >> 2;
        Self {
            platform,
            config,
            telemetry: Telemetry::default(),
            wifi: Wifi::default(),
            stream: Stream::default(),
            outbox: Outbox::default(),
            notes: Notes {
                revision,
                newest: slot,
                saves: count,
                sweep: None,
                button: PanelButton::default(),
                planned: None,
                rounds: LoopWatch::default(),
                last: None,
                lamp: false,
                joined: true,
                looks: Rhythm::new(millis(100)),
            },
        }
    }

    pub fn now(&self) -> Instant {
        self.platform.now()
    }

    pub fn shared<R>(&self, work: impl FnOnce(&mut Shared) -> R) -> R {
        self.platform.shared().with(work)
    }

    pub fn state(&self) -> InputState {
        self.shared(|shared| shared.state())
    }

    pub const fn revision(&self) -> u32 {
        self.notes.revision
    }

    /// Requests that were prepared before this no longer fit.
    pub const fn revise(&mut self) {
        self.notes.revision = self.notes.revision.wrapping_add(1);
    }

    /// The text in the language of the desk.
    pub fn say<'a>(&self, polish: &'a str, english: &'a str) -> &'a str {
        self.config.language.say(polish, english)
    }

    pub fn game_runs(&self) -> bool {
        self.telemetry.playing(self.now())
    }

    pub fn links(&self) -> Links {
        Links {
            cable: self.platform.cable_open(),
            stream: self.stream_connected(),
        }
    }

    pub const fn sweeping(&self) -> bool {
        self.notes.sweep.is_some()
    }

    pub fn health(&self) -> SystemHealth {
        let memory = self.platform.memory();
        SystemHealth {
            rounds: self.notes.rounds,
            free_memory: memory.free,
            memory: memory.all,
            restart: self.platform.restarted(),
        }
    }

    /// Restart after the current web answer went out.
    pub fn restart_soon(&mut self, start: Start) {
        let at = self.now() + millis(500);
        self.notes.planned = Some(Planned { start, at });
    }

    /// When it is time for that.
    pub fn restarts(&self) -> Option<Start> {
        let planned = self.notes.planned.filter(|planned| planned.at < self.now());
        planned.map(|planned| planned.start)
    }

    /// False when the flash does not take it: the old copy stays there, and the next save tries again.
    pub fn save(&mut self) -> bool {
        self.revise();
        let count = self.notes.saves.wrapping_add(1);
        let next = self.notes.newest.other();
        let image = settings::write(&self.config, count);
        let stored = image.is_some_and(|image| self.platform.store(next, &image));
        if stored {
            self.notes.newest = next;
            self.notes.saves = count;
        }
        stored
    }

    /// For what somebody waits for: refused by the flash, it is as it was `before`, so that the same can be tried again.
    #[must_use]
    pub fn save_or(&mut self, before: Config) -> bool {
        let stored = self.save();
        if !stored {
            for number in 0..LEVERS {
                let lever = before.lever(number).copied();
                if self.config.lever(number).copied() != lever {
                    self.use_lever(number, lever);
                }
            }
            self.config = before;
        }
        stored
    }

    /// Changes one lever for both cores and stores it.
    #[must_use]
    pub fn store_lever(&mut self, number: usize, lever: Option<LeverConfig>) -> bool {
        let before = self.config.clone();
        self.use_lever(number, lever);
        self.save_or(before)
    }

    fn use_lever(&mut self, number: usize, lever: Option<LeverConfig>) {
        if let Some(place) = self.config.levers.get_mut(number) {
            *place = lever;
            self.shared(|shared| shared.set_lever(number, lever));
        }
    }

    /// Store a lever's current position as one end or as neutral.
    ///
    /// # Errors
    /// The lever cannot have this point here. Nothing changed.
    pub fn calibrate(&mut self, number: usize, point: CalPoint) -> Result<(), CalibrationError> {
        let state = self.state();
        let now = state.levers.get(number).copied().unwrap_or_default();
        let lever = self.config.lever(number).copied();
        let mut next = lever
            .filter(|_| now.status.works())
            .ok_or(CalibrationError::Sensor)?;
        if point == CalPoint::Neutral {
            if !next.needs_neutral_point() {
                return Err(CalibrationError::NoManualNeutral);
            }
            if next.source.is_module() && next.range().is_none() {
                return Err(CalibrationError::MissingStops);
            }
        }
        next.set(point, now.raw);
        if next.centered_drive() && !next.center_drive() && next.ends().is_some() {
            // Replacing the first stop may spoil an older pair. The other stop is stored next.
            if point == CalPoint::High {
                return Err(CalibrationError::Travel);
            }
            next.high = None;
            next.neutral = None;
        }
        if next.source.is_module() && point == CalPoint::Neutral && !next.calibrated() {
            return Err(CalibrationError::NeutralAtStop);
        }
        if self.store_lever(number, Some(next)) {
            Ok(())
        } else {
            Err(CalibrationError::NotStored)
        }
    }

    #[must_use]
    pub fn reset_lever(&mut self, number: usize) -> bool {
        let lever = self.config.lever(number);
        let reset = lever.map(|lever| lever.replaced(lever.source, lever.kind));
        self.store_lever(number, reset)
    }

    /// Follow every lever for five seconds and take the ends.
    pub fn start_sweep(&mut self) {
        self.notes.sweep = Some(Sweep {
            began: self.now(),
            levers: [None; LEVERS],
        });
    }

    fn sweep_on(&mut self) {
        const LENGTH: Duration = seconds(5);
        let Some(mut sweep) = self.notes.sweep else {
            return;
        };
        let state = self.state();
        for used in self.config.used() {
            // A lever without a reading says 0, which is no end of it.
            let now = state.levers.get(used.number);
            let now = now.filter(|lever| lever.status.works());
            if let (Some(sweep), Some(now)) = (sweep.levers.get_mut(used.number), now) {
                let sweep = sweep.get_or_insert_with(|| LeverSweep::begin(now.raw));
                sweep.update(used.lever.source, now.raw);
            }
        }
        if since(self.now(), sweep.began) < LENGTH {
            self.notes.sweep = Some(sweep);
            return;
        }
        self.notes.sweep = None;
        for (number, sweep) in sweep.levers.iter().enumerate() {
            let lever = self.config.lever(number).copied();
            if let Some(mut lever) = lever
                && sweep.is_some_and(|sweep| sweep.finish(&mut lever))
            {
                self.use_lever(number, Some(lever));
            }
        }
        self.save();
    }

    /// The panel has no screen: hold its calibration button for three seconds instead.
    fn panel_button(&mut self) {
        const HOLD: Duration = seconds(3);
        if self.config.layout != Layout::Panel || self.platform.high(panel::CALIBRATE) {
            self.notes.button = PanelButton::default();
            return;
        }
        let now = self.now();
        let began = *self.notes.button.since.get_or_insert(now);
        if !self.notes.button.used && !self.sweeping() && since(now, began) >= HOLD {
            self.notes.button.used = true;
            self.start_sweep();
        }
    }

    /// Off in use, fast blink while sweeping, slow blink when a lever needs attention.
    fn status_lamp(&mut self) {
        let state = self.state();
        let fine = |status| matches!(status, LeverStatus::Off | LeverStatus::Ok);
        let period = if self.sweeping() {
            Some(millis(100))
        } else if state.levers.iter().all(|lever| fine(lever.status)) {
            None
        } else {
            Some(millis(500))
        };
        let odd = |period: Duration| self.now().as_ticks() / period.as_ticks() % 2 == 1;
        let on = period.is_some_and(odd);
        // On the Pico 2 W the lamp hangs on the radio chip: ask it only for a change.
        if on != self.notes.lamp {
            self.notes.lamp = on;
            self.platform.status_lamp(on);
        }
    }

    /// A new desk takes the modules it finds as its levers, as soon as they have power. The next save makes that final.
    fn assign_modules(&mut self) {
        if self.config.assigned || self.config.layout != Layout::Platform {
            return;
        }
        let state = self.state();
        if !state.searched || state.modules.is_empty() {
            return;
        }
        self.config.assign_modules(state.modules);
        let (levers, direction) = (self.config.levers, self.config.direction);
        self.shared(|shared| {
            for (number, lever) in levers.into_iter().enumerate() {
                shared.set_lever(number, lever);
            }
            shared.set_direction(direction);
        });
        self.revise();
    }

    /// The DATA socket on the main board reports a computer. The own socket of the Pico does so through the 5 V in it.
    fn find_computer(&mut self) {
        let now = self.now();
        if !self.notes.looks.due(now) {
            return;
        }
        let wanted = !self.state().data_socket_empty || self.platform.own_socket_powered();
        if wanted != self.notes.joined {
            self.notes.joined = wanted;
            self.platform.join_computer(wanted);
        }
    }

    /// Everything but the screen and the web server.
    pub fn poll(&mut self) {
        let now = self.now();
        if let Some(last) = self.notes.last.replace(now) {
            self.notes.rounds.add(since(now, last), now);
        }
        self.sweep_on();
        self.panel_button();
        self.assign_modules();
        self.find_computer();
        self.poll_network();
        self.listen();
        let situation = if !self.links().any() {
            Situation::Alone
        } else if self.game_runs() || self.sweeping() {
            Situation::Busy
        } else {
            Situation::Idle
        };
        let lit = self.telemetry.lit(now);
        let (lamps, positions) = (self.config.lamps, self.telemetry.knob_positions());
        self.shared(|shared| {
            shared.beat(situation, now);
            shared.set_lit(lit);
            shared.set_lamps(lamps);
            if let Some(positions) = positions {
                shared.set_knob_positions(positions);
            }
        });
        self.status_lamp();
    }

    /// Reads what `CabBridge` sends.
    fn listen(&mut self) {
        let now = self.now();
        while let Some(byte) = self.platform.cable_read() {
            self.telemetry.feed(byte, now);
        }
        while let Some(byte) = self.stream_byte() {
            self.telemetry.feed(byte, now);
        }
        self.telemetry.expire(now);
    }
}
