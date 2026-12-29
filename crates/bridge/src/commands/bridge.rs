use crate::mqtt;
use crate::state::Bridge;

pub fn get_bridge_mode(app: &Bridge) -> String {
    let state = app.state();
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    s.bridge_mode.clone()
}

pub fn set_bridge_mode(mode: String, app: &Bridge) -> Result<(), String> {
    let state = app.state();
    let valid = ["Mqtt", "Disabled"];
    if !valid.contains(&mode.as_str()) {
        return Err(format!("Invalid bridge mode '{mode}'. Valid: {valid:?}"));
    }
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    mqtt::link_lost(&mut s);
    s.user_settings.bridge_mode = Some(mode.clone());
    s.bridge_mode = mode;
    if let Err(e) = s.save_settings() {
        log::warn!("Failed to save settings: {e}");
    }
    drop(s);
    mqtt::restart(app);
    Ok(())
}

pub fn mqtt_status(app: &Bridge) -> bool {
    let state = app.state();
    state
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .mqtt_connected
}
