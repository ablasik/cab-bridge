//! The app without its window: the link to the desk, the link to the game and the vehicle profiles.

pub mod commands;
pub mod error;
pub mod events;
pub mod models;
pub mod mqtt;
pub mod profile;
pub mod serial;
pub mod settings;
pub mod state;

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use state::{AppState, Bridge};

/// Loads the settings and connects to the game. `data` is the app's own folder.
pub fn start(data: PathBuf, bundled: PathBuf) -> Bridge {
    make_folder(&data);
    tracing::info!(folder = %data.display(), "Settings folder");
    tracing::info!(folder = %bundled.display(), "Bundled profiles");
    let user_settings = settings::load(&data);
    let bridge_mode = user_settings.bridge_mode.unwrap_or_default();
    let profile_dirs = profile::ProfileDirs {
        user: data.join("profiles"),
        bundled,
    };
    // A game whose file is gone: SimRail again.
    let mut games = profile::list_games(&profile_dirs).into_iter();
    let wanted = user_settings.game.as_deref().unwrap_or(models::SIMRAIL);
    let game = games.find(|g| g.id == wanted).unwrap_or_default();
    let bridge = Bridge::new(AppState {
        profile_dirs,
        game,
        settings_dir: data,
        user_settings,
        bridge_mode,
        ..Default::default()
    });
    mqtt::restart(&bridge);
    bridge
}

fn make_folder(folder: &std::path::Path) {
    if let Err(e) = std::fs::create_dir_all(folder) {
        tracing::warn!(cause = %e, "The settings folder could not be created");
    }
}

/// Lets go of the controls and tells the game so.
pub fn stop(bridge: &Bridge) {
    let mut s = bridge.lock();
    if let Some(cancel) = s.serial_cancel.take() {
        cancel.store(true, Ordering::Relaxed);
        tracing::info!("Serial reader stopped when the app closed");
        mqtt::link_lost(&mut s);
    }
    s.serial_connected = false;
    s.serial_port = None;
    drop(s);
    // The MQTT thread needs a moment to send that.
    std::thread::sleep(std::time::Duration::from_millis(200));
}
