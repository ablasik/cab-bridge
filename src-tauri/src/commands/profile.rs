use std::sync::Mutex;

use tauri::{AppHandle, Runtime, State};

use crate::models::{ControllerProfile, ProfileSummary};
use crate::mqtt;
use crate::profile::{self, ProfileDirs};
use crate::state::AppState;

fn dirs_and_language(state: &Mutex<AppState>) -> (ProfileDirs, String) {
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    (s.profile_dirs.clone(), s.language.clone())
}

/// Language of the names in the active profile and of the controller's screen.
#[tauri::command]
pub fn set_language(language: String, state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    if !["en", "pl"].contains(&language.as_str()) {
        return Err(format!("Unknown language '{language}'"));
    }
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    s.active_profile = s.active_profile.take().map(|p| p.localized(&language));
    s.language = language;
    Ok(())
}

/// The names of an edited, unsaved profile in the current language.
#[tauri::command]
pub fn localize_profile(
    profile_data: ControllerProfile,
    state: State<'_, Mutex<AppState>>,
) -> ControllerProfile {
    profile_data.localized(&dirs_and_language(&state).1)
}

#[tauri::command]
pub fn list_profiles(state: State<'_, Mutex<AppState>>) -> Result<Vec<ProfileSummary>, String> {
    let (dirs, language) = dirs_and_language(&state);
    Ok(profile::list_profiles(&dirs, &language))
}

#[tauri::command]
pub fn load_profile(
    name: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<ControllerProfile, String> {
    let (dirs, language) = dirs_and_language(&state);
    Ok(profile::load_profile_by_name(&dirs, &name)?.localized(&language))
}

#[tauri::command]
pub fn set_active_profile<R: Runtime>(
    name: String,
    app: AppHandle<R>,
    state: State<'_, Mutex<AppState>>,
) -> Result<ControllerProfile, String> {
    let (dirs, language) = dirs_and_language(&state);
    let p = profile::load_profile_by_name(&dirs, &name)?.localized(&language);

    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    mqtt::link_lost(&mut s);
    s.stepped_last_step.clear();
    s.active_profile = Some(p.clone());
    s.user_settings.last_profile = Some(name);
    if let Err(e) = s.save_settings() {
        log::warn!("Failed to save settings: {e}");
    }
    drop(s);
    mqtt::restart(&app);
    Ok(p)
}

#[tauri::command]
pub fn get_active_profile(
    state: State<'_, Mutex<AppState>>,
) -> Result<Option<ControllerProfile>, String> {
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    Ok(s.active_profile.clone())
}

#[tauri::command]
pub fn get_last_profile(state: State<'_, Mutex<AppState>>) -> Option<String> {
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    s.user_settings.last_profile.clone()
}

/// `original_name` is the name it was loaded with, None for a new profile. Another name renames it.
#[tauri::command]
pub fn save_profile(
    profile_data: ControllerProfile,
    original_name: Option<String>,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    let result = profile::validate(&profile_data);
    if !result.is_valid {
        return Err(result.errors.join("; "));
    }
    let (dirs, _) = dirs_and_language(&state);
    profile::store(&dirs, &profile_data, original_name.as_deref())?;

    // The stored stops of the levers are kept by name.
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = original_name.filter(|n| *n != profile_data.name)
        && let Some(stops) = s.user_settings.calibrations.remove(&old)
    {
        let name = profile_data.name;
        s.user_settings.calibrations.insert(name, stops);
        s.save_settings()?;
    }
    Ok(())
}

#[tauri::command]
pub fn delete_profile(
    name: String,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    let (dirs, _) = dirs_and_language(&state);
    profile::delete_profile(&dirs, &name)?;

    // If deleted profile was active, clear it
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    if s.active_profile.as_ref().is_some_and(|p| p.name == name) {
        mqtt::link_lost(&mut s);
        s.active_profile = None;
        s.user_settings.last_profile = None;
        if let Err(e) = s.save_settings() {
            log::warn!("Failed to save settings: {e}");
        }
        drop(s);
        mqtt::restart(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn duplicate_profile(
    source_name: String,
    new_name: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<ControllerProfile, String> {
    let (dirs, language) = dirs_and_language(&state);
    let mut p = profile::load_profile_by_name(&dirs, &source_name)?;
    p.name = new_name;
    profile::store(&dirs, &p, None)?;
    Ok(p.localized(&language))
}

#[tauri::command]
pub fn validate_profile(profile_data: ControllerProfile) -> profile::ValidationResult {
    profile::validate(&profile_data)
}

#[tauri::command]
pub fn import_profile(
    path: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<ControllerProfile, String> {
    let mut p = profile::load_profile_from_path(std::path::Path::new(&path))?;
    let result = profile::validate(&p);
    if !result.is_valid {
        return Err(result.errors.join("; "));
    }
    let (dirs, language) = dirs_and_language(&state);
    p.name = profile::free_name(&dirs, &p.name);
    profile::store(&dirs, &p, None)?;
    Ok(p.localized(&language))
}

#[tauri::command]
pub fn export_profile(
    name: String,
    path: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    let (dirs, _) = dirs_and_language(&state);
    let p = profile::load_profile_by_name(&dirs, &name)?;
    let json = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| format!("Failed to export: {e}"))
}
