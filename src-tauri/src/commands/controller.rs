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

#[tauri::command(async)]
pub fn set_haptics(
    lever: u8,
    feel: u8,
    strength: u8,
    damping: u8,
    revision: u32,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    let form = format!(
        "lever={lever}&feel={feel}&strength={strength}&damping={damping}&revision={revision}"
    );
    ask(&state, "/api/haptics", Some(form)).map(drop)
}

#[tauri::command(async)]
pub fn test_lamps(enabled: bool, state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    ask(
        &state,
        "/api/test-lamps",
        Some(format!("enabled={}", u8::from(enabled))),
    )
    .map(drop)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CurveMode {
    Trial,
    Apply,
    Stop,
}

#[derive(serde::Deserialize)]
pub struct CurveRequest {
    lever: u8,
    mode: CurveMode,
    revision: u32,
    base: u8,
    strength: u8,
    damping: u8,
    points: Vec<[i16; 3]>,
}

impl CurveRequest {
    fn form(&self) -> Result<String, String> {
        let mode = match self.mode {
            CurveMode::Trial => "trial",
            CurveMode::Apply => "apply",
            CurveMode::Stop => return Ok(format!("lever={}&mode=stop", self.lever)),
        };
        if !(2..=80).contains(&self.points.len()) {
            return Err("Invalid curve".into());
        }
        let points = self
            .points
            .iter()
            .map(|[x, a, b]| format!("{x}:{a}:{b}"))
            .collect::<Vec<_>>()
            .join(",");
        Ok(format!(
            "lever={}&mode={mode}&revision={}&base={}&strength={}&damping={}&points={points}",
            self.lever, self.revision, self.base, self.strength, self.damping
        ))
    }
}

#[tauri::command(async)]
pub fn set_curve(request: CurveRequest, state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    ask(&state, "/api/curve", Some(request.form()?)).map(drop)
}

/// Zones are percentages of the travel. `brake` is a lever with two ends and no neutral position. The controller refuses
/// a lever that was read before its last change, its `revision`.
#[tauri::command(async)]
pub fn set_lever(
    lever: u8,
    zone: f64,
    emergency: f64,
    brake: bool,
    revision: Option<u32>,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    let brake = u8::from(brake);
    let mut form = format!("lever={lever}&zone={zone}&emergency={emergency}&brake={brake}");
    if let Some(revision) = revision {
        form += &format!("&revision={revision}");
    }
    ask(&state, "/api/lever", Some(form)).map(drop)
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

/// Only write to a destination explicitly chosen in the desktop file dialog.
#[tauri::command(async)]
pub fn export_curve(app: tauri::AppHandle, json: String) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    if json.len() > 32768 || !serde_json::from_str::<Value>(&json).is_ok_and(|v| v.is_object()) {
        return Err("Invalid curve".into());
    }
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("JSON", &["json"])
        .set_file_name("DragonBridge-haptics.json")
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
    {
        return Err("Choose a JSON file".into());
    }
    std::fs::write(path, json).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod curve_tests {
    use super::*;
    #[test]
    fn curve_form_has_only_bounded_numeric_fields_and_stop_is_independent() {
        let mut r = CurveRequest {
            lever: 1,
            mode: CurveMode::Trial,
            base: 10,
            strength: 60,
            damping: 35,
            revision: 13,
            points: vec![[-4444, 10, 20], [4444, -30, -20]],
        };
        assert_eq!(
            r.form().unwrap(),
            "lever=1&mode=trial&revision=13&base=10&strength=60&damping=35&points=-4444:10:20,4444:-30:-20"
        );
        r.points = vec![[0, 0, 0]; 81];
        assert!(r.form().is_err());
        r.mode = CurveMode::Stop;
        assert_eq!(r.form().unwrap(), "lever=1&mode=stop");
    }
}
