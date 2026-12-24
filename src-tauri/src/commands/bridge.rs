use std::sync::Mutex;

use tauri::{AppHandle, Runtime, State};

use crate::models::presets::{self, ManipulatorPreset};
use crate::mqtt;
use crate::state::AppState;

#[tauri::command]
pub fn get_bridge_mode(state: State<'_, Mutex<AppState>>) -> String {
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    s.bridge_mode.clone()
}

#[tauri::command]
pub fn set_bridge_mode<R: Runtime>(
    mode: String,
    app: AppHandle<R>,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    let valid = ["Mqtt", "Disabled"];
    if !valid.contains(&mode.as_str()) {
        return Err(format!("Invalid bridge mode '{mode}'. Valid: {valid:?}"));
    }
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    mqtt::link_lost(&mut s);
    s.user_settings.bridge_mode = Some(mode.clone());
    s.bridge_mode = mode;
    if let Err(e) = s.save_settings() {
        log::warn!("Failed to save settings: {e}");
    }
    drop(s);
    mqtt::restart(&app);
    Ok(())
}

#[tauri::command]
pub fn mqtt_status(state: State<'_, Mutex<AppState>>) -> bool {
    state
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .mqtt_connected
}

#[tauri::command]
pub fn get_manipulator_presets() -> Vec<ManipulatorPreset> {
    presets::all_presets()
}
