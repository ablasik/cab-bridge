pub mod commands;
pub mod events;
pub mod models;
pub mod mqtt;
pub mod profile;
pub mod serial;
pub mod settings;
pub mod state;

use std::sync::Mutex;
use std::sync::atomic::Ordering;

use tauri::Manager;

use commands::bridge::{get_bridge_mode, mqtt_status, set_bridge_mode};
use commands::controller::{
    calibrate_lever, controller_config, controller_state, export_curve, set_curve, set_haptics,
    set_lever, test_lamps,
};
use commands::profile::{
    delete_profile, duplicate_profile, export_profile, get_active_profile, get_last_profile,
    import_profile, list_profiles, load_profile, localize_profile, save_profile,
    set_active_profile, set_language, validate_profile,
};
use commands::serial::{
    find_controller, get_last_serial, list_serial_ports, save_calibration, serial_connect,
    serial_disconnect, serial_status,
};
use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // Two running apps would take the connection to the game from each other. Has to be the first plugin.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                window.unminimize().ok();
                window.set_focus().ok();
            }
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(AppState::default()))
        .invoke_handler(tauri::generate_handler![
            list_profiles,
            load_profile,
            set_active_profile,
            get_active_profile,
            get_last_profile,
            list_serial_ports,
            find_controller,
            serial_connect,
            serial_disconnect,
            serial_status,
            get_last_serial,
            get_bridge_mode,
            set_bridge_mode,
            mqtt_status,
            save_calibration,
            controller_config,
            controller_state,
            set_lever,
            export_curve,
            set_curve,
            set_haptics,
            test_lamps,
            calibrate_lever,
            save_profile,
            delete_profile,
            duplicate_profile,
            validate_profile,
            set_language,
            localize_profile,
            import_profile,
            export_profile,
        ])
        .setup(|app| {
            // Resolve OS-standard directories via Tauri path API.
            // Settings go to %APPDATA%/com.dragonbridge.app/ (writable in production).
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
            std::fs::create_dir_all(&data_dir).ok();

            // Bundled profiles: prefer resource_dir (production bundle), fall back to dev walk-up.
            let bundled = app
                .path()
                .resource_dir()
                .ok()
                .map(|d| d.join("profiles"))
                .filter(|d| d.is_dir())
                .unwrap_or_else(profile::profiles_dir);

            log::info!("Settings dir: {}", data_dir.display());
            log::info!("Bundled profiles: {}", bundled.display());

            // Load settings from proper location and hydrate state.
            let user_settings = settings::load(&data_dir);
            // Older versions also saved "KeypressLegacy" here.
            let bridge_mode = match user_settings.bridge_mode.as_deref() {
                Some("Disabled") => "Disabled",
                _ => "Mqtt",
            }
            .to_string();

            let state = app.state::<Mutex<AppState>>();
            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
            s.profile_dirs = profile::ProfileDirs {
                user: data_dir.join("profiles"),
                bundled,
            };
            s.settings_dir = data_dir;
            s.user_settings = user_settings;
            s.bridge_mode = bridge_mode;
            drop(s);
            mqtt::restart(app.handle());

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            let state = app_handle.state::<Mutex<AppState>>();
            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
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
    });
}
