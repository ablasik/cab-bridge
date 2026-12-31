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
    // The next game does not know their topics.
    s.unsent_releases.clear();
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
