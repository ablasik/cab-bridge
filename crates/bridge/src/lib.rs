//! The app without its window: the link to the desk, the link to the game and the vehicle profiles.

pub mod commands;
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
    std::fs::create_dir_all(&data).ok();
    log::info!("Settings dir: {}", data.display());
    log::info!("Bundled profiles: {}", bundled.display());
    let user_settings = settings::load(&data);
    // Older versions also saved "KeypressLegacy" here.
    let bridge_mode = match user_settings.bridge_mode.as_deref() {
        Some("Disabled") => "Disabled",
        _ => "Mqtt",
    };
    let bridge = Bridge::new(AppState {
        profile_dirs: profile::ProfileDirs {
            user: data.join("profiles"),
            bundled,
        },
        settings_dir: data,
        user_settings,
        bridge_mode: bridge_mode.into(),
        ..Default::default()
    });
    mqtt::restart(&bridge);
    bridge
}

/// Lets go of the controls and tells the game so.
pub fn stop(bridge: &Bridge) {
    let mut s = bridge.state().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(cancel) = s.serial_cancel.take() {
        cancel.store(true, Ordering::Relaxed);
        log::info!("Serial reader stopped on app exit");
        mqtt::link_lost(&mut s);
    }
    s.serial_connected = false;
    s.serial_port = None;
    drop(s);
    // The MQTT thread needs a moment to send that.
    std::thread::sleep(std::time::Duration::from_millis(200));
}
