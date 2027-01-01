use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::Instant;

use crate::events::Event;
use crate::models::{ControllerProfile, ControllerState, Game, Language, SimulatorState};
use crate::profile::ProfileDirs;
use crate::settings::{self, BridgeMode, UserSettings};

type Listener = Box<dyn Fn(&Event) + Send + Sync>;

/// The running bridge. Every copy is the same one.
#[derive(Clone)]
pub struct Bridge(Arc<Inner>);

struct Inner {
    state: Mutex<AppState>,
    listeners: RwLock<Vec<Listener>>,
}

impl Bridge {
    pub fn new(state: AppState) -> Self {
        Self(Arc::new(Inner {
            state: Mutex::new(state),
            listeners: RwLock::default(),
        }))
    }

    /// The state for as long as the guard lives. A thread that panicked with it does not take it along.
    pub fn lock(&self) -> MutexGuard<'_, AppState> {
        self.0
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Called on the thread the event comes from, some of them with the state locked: a listener only passes it on.
    pub fn listen(&self, listener: impl Fn(&Event) + Send + Sync + 'static) {
        let mut all = self.0.listeners.write().unwrap_or_else(|e| e.into_inner());
        all.push(Box::new(listener));
    }

    pub fn emit(&self, event: &Event) {
        let all = self.0.listeners.read().unwrap_or_else(|e| e.into_inner());
        all.iter().for_each(|listener| listener(event));
    }
}

/// A release that went out. Until the game answers it may be lost with the connection.
pub struct SentRelease {
    pub value: f64,
    pub at: Instant,
}

impl SentRelease {
    pub fn now(value: f64) -> Self {
        let at = Instant::now();
        Self { value, at }
    }
}

/// What a button gives when it is let go of, on the topics where its press went out.
pub struct Rest {
    pub topics: Vec<String>,
    pub value: f64,
}

/// The end of a connection to the game.
#[derive(Default)]
pub struct Leaving {
    pub now: AtomicBool,
    /// The game of this connection. The next one may read its values in another way.
    pub game: Game,
    /// Releases that the full queue refused, and those of the screen that were not due yet. Nobody else tells the game about them any more.
    pub last: Mutex<BTreeMap<String, f64>>,
}

impl Leaving {
    pub fn last(&self) -> MutexGuard<'_, BTreeMap<String, f64>> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The state behind a [`Bridge`].
pub struct AppState {
    /// Directory for user settings (resolved via the data folder of the system).
    pub settings_dir: PathBuf,
    pub profile_dirs: ProfileDirs,
    pub active_profile: Option<ControllerProfile>,
    pub user_settings: UserSettings,
    pub controller_state: ControllerState,
    pub simulator_state: SimulatorState,
    pub serial_connected: bool,
    pub serial_port: Option<String>,
    pub serial_cancel: Option<Arc<AtomicBool>>,
    pub mqtt_connected: bool,
    pub game: Game,
    /// The last value of the cab topic of the game.
    pub reported_cab: Option<Vec<u8>>,
    pub mqtt_client: Option<rumqttc::Client>,
    pub mqtt_cancel: Option<Arc<Leaving>>,
    pub mqtt_thread: Option<std::thread::JoinHandle<()>>,
    /// Last value sent per topic.
    pub mqtt_sent: HashMap<String, f32>,
    /// Buttons of the last frame. None after a connect: what is pressed then has not been pressed now.
    pub last_buttons: Option<u64>,
    /// By the index of a button whose press went out. It can be let go of while the game is not connected.
    pub rests: BTreeMap<u8, Rest>,
    /// Topics of the switching buttons whose last press meant "on".
    pub switched_on: HashSet<String>,
    /// Drive levers that stay without power after a lost link, until they pass through zero.
    pub drive_held: HashSet<String>,
    /// Topics that got power from a button or from the desk's screen, not from a lever.
    pub given_power: BTreeSet<String>,
    /// When to send every lever again, because another cab is active.
    pub resend_levers: Option<Instant>,
    /// Topics of levers and emergency brakes that the game has to hear again, also unchanged.
    pub unheard: HashSet<String>,
    /// Releases and zeros that did not go out. They go out as soon as the game takes them.
    pub unsent_releases: BTreeMap<String, f64>,
    /// Functions pressed on the screen that are still to be let go of, with the value for that. The screen does it after a
    /// moment. A newer value on the topic takes its place.
    pub screen_releases: BTreeMap<String, f64>,
    /// The last releases that the game may not have heard. They go out again after a connect.
    pub sent_releases: BTreeMap<String, SentRelease>,
    /// Topics whose last value came from a pressed button. A lever at its end can give the same value.
    pub from_button: BTreeSet<String>,
    /// Levers without a position since the desk was lost with the emergency brake on. It stays on until they have one.
    pub missing_levers: BTreeSet<u8>,
    pub bridge_mode: BridgeMode,
    /// Language of the app and of the controller's screen.
    pub language: Language,
    /// Last stepped-normalization output per axis index (runtime only, not persisted).
    pub stepped_last_step: HashMap<u8, usize>,
}

impl AppState {
    /// Persist current user settings to disk.
    ///
    /// # Errors
    ///
    /// Fails when the folder or the file of the settings cannot be written.
    pub fn save_settings(&self) -> crate::error::Result {
        settings::save(&self.settings_dir, &self.user_settings)
    }

    /// The same where a failure is no reason to stop: it only goes to the log.
    pub fn try_save_settings(&self) {
        if let Err(e) = self.save_settings() {
            tracing::warn!(cause = %e.full(), "Failed to save the settings");
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            settings_dir: PathBuf::new(),
            profile_dirs: ProfileDirs::default(),
            active_profile: None,
            user_settings: UserSettings::default(),
            controller_state: ControllerState::default(),
            simulator_state: SimulatorState::default(),
            serial_connected: false,
            serial_port: None,
            serial_cancel: None,
            mqtt_connected: false,
            game: Game::default(),
            reported_cab: None,
            mqtt_client: None,
            mqtt_cancel: None,
            mqtt_thread: None,
            mqtt_sent: HashMap::new(),
            last_buttons: None,
            rests: BTreeMap::new(),
            switched_on: HashSet::new(),
            drive_held: HashSet::new(),
            given_power: BTreeSet::new(),
            resend_levers: None,
            unheard: HashSet::new(),
            unsent_releases: BTreeMap::new(),
            screen_releases: BTreeMap::new(),
            sent_releases: BTreeMap::new(),
            from_button: BTreeSet::new(),
            missing_levers: BTreeSet::new(),
            bridge_mode: BridgeMode::default(),
            language: Language::default(),
            stepped_last_step: HashMap::new(),
        }
    }
}
