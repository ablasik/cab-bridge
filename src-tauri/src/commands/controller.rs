use std::sync::Mutex;

use serde_json::Value;
use tauri::State;

use crate::serial::settings_page;
use crate::state::AppState;

fn ask(state: &Mutex<AppState>, path: &str, form: Option<String>) -> Result<String, String> {
    let (port, key) = {
        let s = state.lock().unwrap_or_else(|e| e.into_inner());
        (s.serial_port.clone(), s.user_settings.desk_key.clone())
    };
    let port = port.ok_or("Controller not connected")?;
    settings_page::request(&port, path, form.as_deref(), key.as_deref())
}

fn ask_json(state: &Mutex<AppState>, path: &str) -> Result<Value, String> {
    serde_json::from_str(&ask(state, path, None)?).map_err(|e| e.to_string())
}

// Async: the controller may take a moment to answer and must not freeze the window.
#[tauri::command(async)]
pub fn controller_config(state: State<'_, Mutex<AppState>>) -> Result<Value, String> {
    ask_json(&state, "/api/config")
}

#[tauri::command(async)]
pub fn controller_state(state: State<'_, Mutex<AppState>>) -> Result<Value, String> {
    ask_json(&state, "/api/state")
}

/// Zones are percentages of the travel. `brake` is a lever with two ends and no neutral position. The controller refuses
/// a lever that was read before its last change, its `revision`.
#[tauri::command(async)]
pub fn set_lever(
    lever: u8,
    zone: f64,
    emergency: f64,
    brake: bool,
    feel: u8,
    revision: Option<u32>,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    let brake = u8::from(brake);
    let mut form =
        format!("lever={lever}&zone={zone}&emergency={emergency}&brake={brake}&feel={feel}");
    if let Some(revision) = revision {
        form += &format!("&revision={revision}");
    }
    ask(&state, "/api/lever", Some(form)).map(drop)
}

/// "again" after a fault, "setup" for the full check that moves the lever, "update" for its firmware.
#[tauri::command(async)]
pub fn order_motor(
    lever: u8,
    order: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    if !["again", "setup", "update"].contains(&order.as_str()) {
        return Err(format!("Unknown order '{order}'"));
    }
    let form = format!("lever={lever}&order={order}");
    ask(&state, "/api/motor", Some(form)).map(drop)
}

/// Store the current position as "low", "neutral" or "high".
#[tauri::command(async)]
pub fn calibrate_lever(
    lever: u8,
    point: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    if !["low", "neutral", "high"].contains(&point.as_str()) {
        return Err(format!("Unknown lever position '{point}'"));
    }
    let form = format!("lever={lever}&point={point}");
    ask(&state, "/api/calibrate", Some(form)).map(drop)
}
