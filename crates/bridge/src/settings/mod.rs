use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{BridgeError, Result};
use crate::models::{AxisCalibration, SIMRAIL};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    #[serde(default)]
    pub last_profile: Option<String>,
    /// The id of the chosen game, None for SimRail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<String>,
    /// The last vehicle in each other game. Older versions of the app know only SimRail and `last_profile`.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub last_vehicles: HashMap<String, String>,
    #[serde(default)]
    pub last_serial: Option<SerialConfig>,
    /// Whether to auto-connect to last serial port on launch.
    /// Set true on connect, false on explicit disconnect.
    #[serde(default)]
    pub auto_connect: bool,
    #[serde(default)]
    pub bridge_mode: Option<BridgeMode>,
    /// What the desk asks for on Wi-Fi. It tells it over the cable.
    #[serde(default)]
    pub desk_key: Option<String>,
    /// Stored stops of the levers: `{ "eu07-basic": { "0": { stepThresholds, hysteresis } } }`
    #[serde(default)]
    pub calibrations: HashMap<String, HashMap<String, AxisCalibration>>,
}

/// Whether the controls go to the game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BridgeMode {
    Disabled,
    /// Also for "`KeypressLegacy`" of older versions.
    #[default]
    #[serde(other)]
    Mqtt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialConfig {
    pub port: String,
    pub baud: u32,
}

impl UserSettings {
    pub fn last_vehicle(&self, game: &str) -> Option<&String> {
        if game == SIMRAIL {
            self.last_profile.as_ref()
        } else {
            self.last_vehicles.get(game)
        }
    }

    pub fn set_last_vehicle(&mut self, game: &str, name: Option<String>) {
        if game == SIMRAIL {
            self.last_profile = name;
        } else if let Some(name) = name {
            self.last_vehicles.insert(game.to_owned(), name);
        } else {
            self.last_vehicles.remove(game);
        }
    }

    /// The stored stops of a lever in a vehicle.
    pub fn calibration_for(&self, profile: &str, axis_index: u8) -> Option<&AxisCalibration> {
        self.calibrations.get(profile)?.get(&axis_index.to_string())
    }

    pub fn set_calibration(&mut self, profile: &str, axis_index: u8, cal: AxisCalibration) {
        self.calibrations
            .entry(profile.to_owned())
            .or_default()
            .insert(axis_index.to_string(), cal);
    }
}

/// Load settings from the given directory.
pub fn load(dir: &Path) -> UserSettings {
    let path = dir.join("settings.json");
    match std::fs::read(&path) {
        Ok(content) => serde_json::from_slice(&content).unwrap_or_else(|e| {
            tracing::error!(cause = %e, "The settings are not readable and start over");
            keep(&path, dir);
            UserSettings::default()
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => UserSettings::default(),
        Err(e) => {
            tracing::error!(cause = %e, "The settings are not readable and start over");
            keep(&path, dir);
            UserSettings::default()
        }
    }
}

/// The next save would write over it.
fn keep(path: &Path, dir: &Path) {
    if let Err(e) = std::fs::rename(path, dir.join("settings.json.bak")) {
        tracing::warn!(cause = %e, "The unreadable settings were not kept");
    }
}

/// The old file stays complete until the new one is, also when the power fails.
///
/// # Errors
///
/// Fails when the new file cannot be written or put in the place of the old one.
pub fn write_file(path: &Path, content: &str) -> std::io::Result<()> {
    let new = path.with_extension("json.new");
    let mut file = std::fs::File::create(&new)?;
    std::io::Write::write_all(&mut file, content.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&new, path)
}

/// Save settings to the given directory.
///
/// # Errors
///
/// Fails when the folder or the file of the settings cannot be written.
pub fn save(dir: &Path, settings: &UserSettings) -> Result {
    let write = || {
        std::fs::create_dir_all(dir)?;
        write_file(
            &dir.join("settings.json"),
            &serde_json::to_string_pretty(settings)?,
        )
    };
    write().map_err(BridgeError::SaveSettings)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings of an older version keep their stops: a file that does not load starts over.
    #[test]
    fn stops_of_an_older_version_are_kept() {
        let old = r#"{"calibrations": {"x": {"0": {"top": 16383, "bottom": 0, "center": 8192, "deadzone": 0.0,
            "stepThresholds": [0, 900], "hysteresis": 300}}}}"#;
        let settings: UserSettings = serde_json::from_str(old).unwrap();
        assert_eq!(
            settings.calibration_for("x", 0).unwrap().step_thresholds,
            [0, 900]
        );
    }

    #[test]
    fn a_mode_of_an_older_version_sends_to_the_game() {
        for (saved, mode) in [
            ("KeypressLegacy", BridgeMode::Mqtt),
            ("Mqtt", BridgeMode::Mqtt),
            ("Disabled", BridgeMode::Disabled),
        ] {
            let settings = serde_json::json!({ "bridgeMode": saved });
            let settings: UserSettings = serde_json::from_value(settings).unwrap();
            assert_eq!(settings.bridge_mode, Some(mode));
        }
    }

    #[test]
    fn damaged_settings_are_kept_as_a_copy() {
        let dir = std::env::temp_dir().join(format!("cabbridge-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for damaged in [&b"{"[..], &b"{\"lastProfile\": \"\xff\"}"[..]] {
            std::fs::write(dir.join("settings.json"), damaged).unwrap();
            load(&dir);
            assert_eq!(
                std::fs::read(dir.join("settings.json.bak")).unwrap(),
                damaged
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
