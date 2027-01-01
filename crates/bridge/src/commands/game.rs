use crate::error::{BridgeError, Result};
use crate::models::{ControllerProfile, Game};
use crate::mqtt;
use crate::profile;
use crate::state::Bridge;

pub fn list_games(app: &Bridge) -> Vec<Game> {
    let dirs = app.lock().profile_dirs.clone();
    profile::list_games(&dirs)
}

pub fn get_game(app: &Bridge) -> Game {
    app.lock().game.clone()
}

/// Lets go of everything in the old game, then connects to this one with its last vehicle, if there is one.
///
/// # Errors
///
/// Fails when there is no such game.
pub fn set_game(id: &str, app: &Bridge) -> Result<Option<ControllerProfile>> {
    let mut games = list_games(app).into_iter();
    let game = games.find(|g| g.id == id);
    let game = game.ok_or_else(|| BridgeError::NoGame(id.to_owned()))?;

    let mut s = app.lock();
    let (dirs, language) = (s.profile_dirs.clone(), s.language);
    mqtt::link_lost(&mut s);
    mqtt::leave_releases(&s);
    // The next game does not know their topics.
    s.unsent_releases.clear();
    s.screen_releases.clear();
    s.sent_releases.clear();
    s.mqtt_sent.clear();
    // Holds until the restart below: a frame in between must not reach the old game with the new vehicle.
    s.mqtt_connected = false;
    s.stepped_last_step.clear();
    let last = s.user_settings.last_vehicle(id).cloned();
    let vehicle = last.and_then(|name| match profile::load_profile_by_name(&dirs, &name) {
        Ok(p) if p.game == id && profile::validate(&p).errors.is_empty() => Some(p),
        // The driver chooses another one.
        Ok(_) | Err(_) => None,
    });
    s.active_profile = vehicle.map(|p| p.localized(language.id()));
    s.user_settings.game = Some(id.to_owned());
    s.game = game;
    s.try_save_settings();
    let active = s.active_profile.clone();
    drop(s);
    mqtt::restart(app);
    Ok(active)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::BridgeMode;
    use crate::state::AppState;

    /// Another game can use the same topics, but it never got the brake or the release.
    #[test]
    fn the_next_game_hears_nothing_of_the_last_one() {
        for known in [true, false] {
            let root = std::env::temp_dir().join(format!("cabbridge-game-{}", std::process::id()));
            let profiles = concat!(env!("CARGO_MANIFEST_DIR"), "/../../profiles");
            let json = include_str!("../../../../profiles/impuls2-desk.json");
            let brake = "physics_input_impuls/emergency_brake_bt";
            let mut s = AppState {
                settings_dir: root.clone(),
                profile_dirs: profile::ProfileDirs {
                    user: root.clone(),
                    bundled: profiles.into(),
                },
                active_profile: serde_json::from_str(json).unwrap(),
                bridge_mode: BridgeMode::Disabled,
                ..Default::default()
            };
            s.user_settings
                .set_last_vehicle("simrail", Some("impuls2-desk".into()));
            s.game.id = "other".into();
            s.mqtt_sent.insert(brake.into(), 1.0);
            let release = crate::state::SentRelease::now(-1.0);
            s.sent_releases.insert(brake.into(), release);
            let leaving = std::sync::Arc::new(crate::state::Leaving::default());
            (s.mqtt_cancel, s.mqtt_connected) = (Some(std::sync::Arc::clone(&leaving)), known);
            s.unsent_releases.insert("a/horn".into(), 0.0);
            s.screen_releases.insert("a/whistle".into(), 0.0);
            let app = Bridge::new(s);
            assert!(set_game("simrail", &app).unwrap().is_some());
            let s = app.lock();
            assert!(s.mqtt_sent.is_empty() && s.sent_releases.is_empty());
            // The old game still hears what its full queue refused and what the screen still presses, if it is there.
            assert!(s.unsent_releases.is_empty() && s.screen_releases.is_empty());
            assert_eq!(leaving.last().contains_key("a/horn"), known);
            assert_eq!(leaving.last().contains_key("a/whistle"), known);
            drop(std::fs::remove_dir_all(&root));
        }
    }
}
