use crate::mqtt;
use crate::settings::BridgeMode;
use crate::state::Bridge;

pub fn get_bridge_mode(app: &Bridge) -> BridgeMode {
    app.lock().bridge_mode
}

/// A setting that cannot be stored only goes to the log.
pub fn set_bridge_mode(mode: BridgeMode, app: &Bridge) {
    let mut s = app.lock();
    mqtt::link_lost(&mut s);
    if mode != BridgeMode::Mqtt {
        mqtt::leave_releases(&s);
    }
    // Until the restart below: a frame in between would press a held button again.
    s.mqtt_connected = false;
    s.user_settings.bridge_mode = Some(mode);
    s.bridge_mode = mode;
    s.try_save_settings();
    drop(s);
    mqtt::restart(app);
}

pub fn mqtt_status(app: &Bridge) -> bool {
    app.lock().mqtt_connected
}
