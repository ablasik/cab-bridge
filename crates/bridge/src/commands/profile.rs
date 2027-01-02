use crate::error::{BridgeError, Result};
use crate::models::{ControllerProfile, Language, ProfileSummary};
use crate::mqtt;
use crate::profile::{self, ProfileDirs};
use crate::state::Bridge;

/// Where the profiles are and which language their names are wanted in.
struct Library {
    dirs: ProfileDirs,
    /// The id of the chosen game.
    game: String,
    language: Language,
}

fn library(app: &Bridge) -> Library {
    let s = app.lock();
    Library {
        dirs: s.profile_dirs.clone(),
        game: s.game.id.clone(),
        language: s.language,
    }
}

/// Language of the names in the active profile and of the controller's screen.
pub fn set_language(language: Language, app: &Bridge) {
    let mut s = app.lock();
    s.active_profile = s.active_profile.take().map(|p| p.localized(language.id()));
    s.language = language;
}

/// The names of an edited, unsaved profile in the current language.
pub fn localize_profile(profile_data: ControllerProfile, app: &Bridge) -> ControllerProfile {
    profile_data.localized(library(app).language.id())
}

/// Why own vehicles are missing, of every game.
pub fn unreadable_profiles(app: &Bridge) -> Vec<BridgeError> {
    profile::unreadable_profiles(&library(app).dirs)
}

/// The vehicles of the chosen game. An unreadable profile is left out.
pub fn list_profiles(app: &Bridge) -> Vec<ProfileSummary> {
    let Library {
        dirs,
        game,
        language,
    } = library(app);
    profile::list_profiles(&dirs, &game, language.id())
}

/// # Errors
///
/// Fails when there is no readable profile of this name.
pub fn load_profile(name: &str, app: &Bridge) -> Result<ControllerProfile> {
    let Library { dirs, language, .. } = library(app);
    Ok(profile::load_profile_by_name(&dirs, name)?.localized(language.id()))
}

/// # Errors
///
/// Fails when there is no readable profile of this name, it has faults, or it is for another game.
pub fn set_active_profile(name: &str, app: &Bridge) -> Result<ControllerProfile> {
    let Library {
        dirs,
        game,
        language,
    } = library(app);
    let p = profile::load_profile_by_name(&dirs, name)?;
    if p.game != game {
        return Err(BridgeError::OtherGame(p.name));
    }
    // A JSON file may have changed outside the editor. Keep the current vehicle on failure.
    ensure_valid(&p)?;
    let p = p.localized(language.id());

    let mut s = app.lock();
    mqtt::link_lost(&mut s);
    // Holds until the restart below: otherwise a frame in between would send the lever to the new vehicle without its
    // pass through zero.
    s.mqtt_connected = false;
    s.stepped_last_step.clear();
    mqtt::forget_levers(&mut s);
    s.active_profile = Some(p.clone());
    s.user_settings
        .set_last_vehicle(&game, Some(name.to_owned()));
    s.try_save_settings();
    drop(s);
    mqtt::restart(app);
    Ok(p)
}

pub fn get_active_profile(app: &Bridge) -> Option<ControllerProfile> {
    let s = app.lock();
    s.active_profile.clone()
}

pub fn get_last_profile(app: &Bridge) -> Option<String> {
    let s = app.lock();
    s.user_settings.last_vehicle(&s.game.id).cloned()
}

fn ensure_valid(profile: &ControllerProfile) -> Result {
    let faults = profile::validate(profile).errors;
    if faults.is_empty() {
        Ok(())
    } else {
        Err(BridgeError::Faulty(faults))
    }
}

/// `original_name` is the name it was loaded with, None for a new profile. Another name renames it.
///
/// # Errors
///
/// Fails when the profile has faults, its name is taken, or it or the moved stops cannot be written.
pub fn save_profile(
    profile_data: ControllerProfile,
    original_name: Option<String>,
    app: &Bridge,
) -> Result {
    ensure_valid(&profile_data)?;
    let dirs = library(app).dirs;
    profile::store(&dirs, &profile_data, original_name.as_deref())?;

    // The stored stops of the levers are kept by name.
    let mut s = app.lock();
    if let Some(old) = original_name.filter(|n| *n != profile_data.name)
        && let Some(stops) = s.user_settings.calibrations.get(&old).cloned()
    {
        // A bundled profile stays under its old name, and so do its stops.
        if profile::load_profile_by_name(&dirs, &old).is_err() {
            s.user_settings.calibrations.remove(&old);
        }
        let name = profile_data.name;
        s.user_settings.calibrations.insert(name, stops);
        s.save_settings()?;
    }
    Ok(())
}

/// # Errors
///
/// Fails for a bundled or unknown profile, and when the file cannot be removed.
pub fn delete_profile(name: &str, app: &Bridge) -> Result {
    let dirs = library(app).dirs;
    profile::delete_profile(&dirs, name)?;

    let active = get_active_profile(app).is_some_and(|p| p.name == name);
    // Only the changed copy is gone: the bundled one takes its place.
    if active && profile::load_profile_by_name(&dirs, name).is_ok() {
        return set_active_profile(name, app).map(drop);
    }
    let gone = profile::load_profile_by_name(&dirs, name).is_err();
    let mut s = app.lock();
    // Another vehicle that gets this name later must not take over the stops.
    if gone && s.user_settings.calibrations.remove(name).is_some() {
        s.try_save_settings();
    }
    // If the deleted profile was active, clear it
    if s.active_profile.as_ref().is_some_and(|p| p.name == name) {
        mqtt::link_lost(&mut s);
        s.mqtt_connected = false;
        s.active_profile = None;
        let game = s.game.id.clone();
        s.user_settings.set_last_vehicle(&game, None);
        s.try_save_settings();
        drop(s);
        mqtt::restart(app);
    }
    Ok(())
}

/// # Errors
///
/// Fails when the source is not there, the new name is taken or the copy cannot be written.
pub fn duplicate_profile(
    source_name: &str,
    new_name: String,
    app: &Bridge,
) -> Result<ControllerProfile> {
    let Library { dirs, language, .. } = library(app);
    let mut p = profile::load_profile_by_name(&dirs, source_name)?;
    p.name = new_name;
    profile::store(&dirs, &p, None)?;
    copy_stops(source_name, &p.name, app);
    Ok(p.localized(language.id()))
}

/// A copy of a vehicle keeps the stored stops of its levers.
pub fn copy_stops(from: &str, to: &str, app: &Bridge) {
    let mut s = app.lock();
    if let Some(stops) = s.user_settings.calibrations.get(from).cloned() {
        s.user_settings.calibrations.insert(to.to_owned(), stops);
        s.try_save_settings();
    }
}

pub fn validate_profile(profile_data: &ControllerProfile) -> profile::ValidationResult {
    profile::validate(profile_data)
}

/// # Errors
///
/// Fails when the file cannot be read, is no valid profile or cannot be stored.
pub fn import_profile(path: &str, app: &Bridge) -> Result<ControllerProfile> {
    let mut p = profile::load_profile_from_path(std::path::Path::new(path))?;
    ensure_valid(&p)?;
    let Library { dirs, language, .. } = library(app);
    p.name = profile::free_name(&dirs, &p.name);
    profile::store(&dirs, &p, None)?;
    Ok(p.localized(language.id()))
}

/// # Errors
///
/// Fails when the profile is not there or the file cannot be written.
pub fn export_profile(name: &str, path: &str, app: &Bridge) -> Result {
    let dirs = library(app).dirs;
    let p = profile::load_profile_by_name(&dirs, name)?;
    let json = serde_json::to_string_pretty(&p).map_err(|e| BridgeError::Export(e.into()))?;
    std::fs::write(path, json).map_err(BridgeError::Export)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Fault;
    use crate::state::AppState;

    /// An own copy of a bundled vehicle comes and goes: the bundled one keeps its stops and takes over again.
    #[test]
    fn a_bundled_vehicle_outlives_its_changed_copy() {
        let dir = std::env::temp_dir().join(format!("cabbridge-bundled-{}", std::process::id()));
        let dirs = ProfileDirs {
            user: dir.join("user"),
            bundled: dir.join("bundled"),
        };
        std::fs::create_dir_all(&dirs.bundled).unwrap();
        std::fs::create_dir_all(&dirs.user).unwrap();
        let json = include_str!("../../../../profiles/impuls2-desk.json");
        std::fs::write(dirs.bundled.join("impuls2-desk.json"), json).unwrap();
        let bundled: ControllerProfile = serde_json::from_str(json).unwrap();
        let name = bundled.name.clone();
        let mut state = AppState {
            profile_dirs: dirs,
            settings_dir: dir.clone(),
            bridge_mode: crate::settings::BridgeMode::Disabled,
            ..Default::default()
        };
        let stops = crate::models::AxisCalibration::default();
        state.user_settings.set_calibration(&name, 0, stops);
        let app = Bridge::new(state);

        let mut own = bundled.clone();
        own.name = "Mine".into();
        save_profile(own, Some(name.clone()), &app).unwrap();
        let kept = |n: &str| app.lock().user_settings.calibration_for(n, 0).is_some();
        let both = [&name, "Mine"].map(kept);
        duplicate_profile("Mine", "Copy".into(), &app).unwrap();
        let copied = kept("Copy");
        delete_profile("Copy", &app).unwrap();
        let after_delete = kept("Copy");

        let mut changed = bundled.clone();
        changed.locomotive = "Changed".into();
        save_profile(changed, Some(name.clone()), &app).unwrap();
        set_active_profile(&name, &app).unwrap();
        delete_profile(&name, &app).unwrap();
        let active = get_active_profile(&app).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(both, [true, true]);
        assert!(copied && !after_delete);
        assert_eq!(active.locomotive, bundled.locomotive);
    }

    #[test]
    fn refusing_a_manually_edited_profile_preserves_the_active_vehicle() {
        let dir = std::env::temp_dir().join(format!("cabbridge-invalid-{}", std::process::id()));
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
            bridge_mode: crate::settings::BridgeMode::Disabled,
            ..Default::default()
        };
        let app = Bridge::new(state);
        let result = set_active_profile(&edited.name, &app);
        let active = get_active_profile(&app).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        let topic = edited.axes[0].mqtt_topic.clone();
        assert!(
            matches!(result, Err(BridgeError::Faulty(f)) if f.contains(&Fault::SameTopic(topic)))
        );
        assert_eq!(active.name, current.name);
    }
}
