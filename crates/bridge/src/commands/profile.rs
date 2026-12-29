use std::sync::Mutex;

use crate::models::{ControllerProfile, ProfileSummary};
use crate::mqtt;
use crate::profile::{self, ProfileDirs};
use crate::state::{AppState, Bridge};

fn dirs_and_language(state: &Mutex<AppState>) -> (ProfileDirs, String) {
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    (s.profile_dirs.clone(), s.language.clone())
}

/// Language of the names in the active profile and of the controller's screen.
pub fn set_language(language: String, app: &Bridge) -> Result<(), String> {
    let state = app.state();
    if !["en", "pl"].contains(&language.as_str()) {
        return Err(format!("Unknown language '{language}'"));
    }
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    s.active_profile = s.active_profile.take().map(|p| p.localized(&language));
    s.language = language;
    Ok(())
}

/// The names of an edited, unsaved profile in the current language.
pub fn localize_profile(profile_data: ControllerProfile, app: &Bridge) -> ControllerProfile {
    let state = app.state();
    profile_data.localized(&dirs_and_language(state).1)
}

pub fn list_profiles(app: &Bridge) -> Result<Vec<ProfileSummary>, String> {
    let state = app.state();
    let (dirs, language) = dirs_and_language(state);
    Ok(profile::list_profiles(&dirs, &language))
}

pub fn load_profile(name: String, app: &Bridge) -> Result<ControllerProfile, String> {
    let state = app.state();
    let (dirs, language) = dirs_and_language(state);
    Ok(profile::load_profile_by_name(&dirs, &name)?.localized(&language))
}

pub fn set_active_profile(name: String, app: &Bridge) -> Result<ControllerProfile, String> {
    let state = app.state();
    let (dirs, language) = dirs_and_language(state);
    let p = profile::load_profile_by_name(&dirs, &name)?;
    // A JSON file may have changed outside the editor. Keep the current vehicle on failure.
    ensure_valid(&p)?;
    let p = p.localized(&language);

    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    mqtt::link_lost(&mut s);
    s.stepped_last_step.clear();
    s.active_profile = Some(p.clone());
    s.user_settings.last_profile = Some(name);
    if let Err(e) = s.save_settings() {
        log::warn!("Failed to save settings: {e}");
    }
    drop(s);
    mqtt::restart(app);
    Ok(p)
}

pub fn get_active_profile(app: &Bridge) -> Result<Option<ControllerProfile>, String> {
    let state = app.state();
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    Ok(s.active_profile.clone())
}

pub fn get_last_profile(app: &Bridge) -> Option<String> {
    let state = app.state();
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    s.user_settings.last_profile.clone()
}

fn ensure_valid(profile: &ControllerProfile) -> Result<(), String> {
    let result = profile::validate(profile);
    if result.is_valid {
        Ok(())
    } else {
        Err(result.errors.join("; "))
    }
}

/// `original_name` is the name it was loaded with, None for a new profile. Another name renames it.
pub fn save_profile(
    profile_data: ControllerProfile,
    original_name: Option<String>,
    app: &Bridge,
) -> Result<(), String> {
    let state = app.state();
    ensure_valid(&profile_data)?;
    let (dirs, _) = dirs_and_language(state);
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

pub fn delete_profile(name: String, app: &Bridge) -> Result<(), String> {
    let state = app.state();
    let (dirs, _) = dirs_and_language(state);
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
        mqtt::restart(app);
    }
    Ok(())
}

pub fn duplicate_profile(
    source_name: String,
    new_name: String,
    app: &Bridge,
) -> Result<ControllerProfile, String> {
    let state = app.state();
    let (dirs, language) = dirs_and_language(state);
    let mut p = profile::load_profile_by_name(&dirs, &source_name)?;
    p.name = new_name;
    profile::store(&dirs, &p, None)?;
    Ok(p.localized(&language))
}

pub fn validate_profile(profile_data: ControllerProfile) -> profile::ValidationResult {
    profile::validate(&profile_data)
}

pub fn import_profile(path: String, app: &Bridge) -> Result<ControllerProfile, String> {
    let state = app.state();
    let mut p = profile::load_profile_from_path(std::path::Path::new(&path))?;
    ensure_valid(&p)?;
    let (dirs, language) = dirs_and_language(state);
    p.name = profile::free_name(&dirs, &p.name);
    profile::store(&dirs, &p, None)?;
    Ok(p.localized(&language))
}

pub fn export_profile(name: String, path: String, app: &Bridge) -> Result<(), String> {
    let state = app.state();
    let (dirs, _) = dirs_and_language(state);
    let p = profile::load_profile_by_name(&dirs, &name)?;
    let json = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| format!("Failed to export: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusing_a_manually_edited_profile_preserves_the_active_vehicle() {
        let dir = std::env::temp_dir().join(format!("dragon-invalid-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let current: ControllerProfile =
            serde_json::from_str(include_str!("../../../../profiles/impuls2-desk.json")).unwrap();
        let mut edited = current.clone();
        edited.name = "edited".into();
        edited.axes[1].mqtt_topic = edited.axes[0].mqtt_topic.clone();
        std::fs::write(
            dir.join("edited.json"),
            serde_json::to_vec(&edited).unwrap(),
        )
        .unwrap();
        let state = AppState {
            active_profile: Some(current.clone()),
            profile_dirs: ProfileDirs {
                user: dir.clone(),
                bundled: dir.clone(),
            },
            settings_dir: dir.clone(),
            bridge_mode: "Disabled".into(),
            ..Default::default()
        };
        let app = Bridge::new(state);
        let result = set_active_profile(edited.name, &app);
        let active = get_active_profile(&app).unwrap().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert!(result.unwrap_err().contains("Duplicate axis topic"));
        assert_eq!(active.name, current.name);
    }
}
