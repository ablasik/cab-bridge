use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::models::{ControllerProfile, ControllerState, SimulatorState};
use crate::profile::ProfileDirs;
use crate::settings::{self, UserSettings};

/// Shared application state, wrapped in Mutex by Tauri's .manage().
pub struct AppState {
    /// Directory for user settings (resolved via app_data_dir in setup).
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
    /// Fixed in the game. The virtual desk (prototypes/virtual-desk) has a game of its own.
    pub mqtt_port: u16,
    pub mqtt_client: Option<rumqttc::Client>,
    pub mqtt_cancel: Option<Arc<AtomicBool>>,
    pub mqtt_thread: Option<std::thread::JoinHandle<()>>,
    /// Last value sent per topic.
    pub mqtt_sent: HashMap<String, f32>,
    /// Buttons of the last frame. None after a connect: what is pressed then has not been pressed now.
    pub last_buttons: Option<u64>,
    /// Topics of the switching buttons whose last press meant "on".
    pub switched_on: HashSet<String>,
    /// Drive levers that stay without power after a lost link, until they pass through zero.
    pub drive_held: HashSet<String>,
    /// When to send every lever again, because another cab is active.
    pub resend_levers: Option<std::time::Instant>,
    pub bridge_mode: String,
    /// Language of the app and of the controller's screen: "en" or "pl".
    pub language: String,
    /// Last stepped-normalization output per axis index (runtime only, not persisted).
    pub stepped_last_step: HashMap<u8, usize>,
}

impl AppState {
    /// Persist current user settings to disk.
    pub fn save_settings(&self) -> Result<(), String> {
        settings::save(&self.settings_dir, &self.user_settings)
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
            mqtt_port: 1883,
            mqtt_client: None,
            mqtt_cancel: None,
            mqtt_thread: None,
            mqtt_sent: HashMap::new(),
            last_buttons: None,
            switched_on: HashSet::new(),
            drive_held: HashSet::new(),
            resend_levers: None,
            bridge_mode: "Mqtt".to_string(),
            language: "en".to_string(),
            stepped_last_step: HashMap::new(),
        }
    }
}
