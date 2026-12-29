use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::events::{Event, SerialConnectionPayload};
use crate::models::AxisCalibration;
use crate::mqtt;
use crate::serial::{reader, wifi};
use crate::settings;
use crate::state::{AppState, Bridge};

pub fn list_serial_ports() -> Result<Vec<String>, String> {
    let ports = serialport::available_ports().map_err(|e| e.to_string())?;
    Ok(ports.into_iter().map(|p| p.port_name).collect())
}

/// The port of the only Raspberry Pi that is plugged in. macOS lists each one twice.
pub fn find_controller() -> Option<String> {
    const RASPBERRY_PI: u16 = 0x2E8A;
    let ports = serialport::available_ports().unwrap_or_default();
    let mut found = ports.into_iter().filter(|p| {
        matches!(&p.port_type, serialport::SerialPortType::UsbPort(usb) if usb.vid == RASPBERRY_PI)
            && !p.port_name.starts_with("/dev/tty.")
    });
    let first = found.next()?;
    found.next().is_none().then_some(first.port_name)
}

/// One connect or disconnect at a time: a second reader could not be stopped any more.
static CHANGING: Mutex<()> = Mutex::new(());

// Async: looking up a controller on Wi-Fi can take seconds and must not freeze the window.
pub fn serial_connect(port: String, baud: u32, app: &Bridge) -> Result<(), String> {
    let state = app.state();
    let _one = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    // Disconnect existing connection first
    stop_reader(state);

    let source: Box<dyn reader::Link> = if port == wifi::HOST {
        let key = {
            let s = state.lock().unwrap_or_else(|e| e.into_inner());
            s.user_settings.desk_key.clone()
        };
        Box::new(wifi::connect(key.as_deref())?)
    } else {
        Box::new(open_serial(&port, baud)?)
    };

    attach(source, port, baud, app);
    Ok(())
}

/// Read the controller on an open link from now on.
pub fn attach(source: Box<dyn reader::Link>, port: String, baud: u32, app: &Bridge) {
    let state = app.state();
    // Update state and persist for auto-reconnect. Locked first: a reader that fails at once has to find itself here.
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    let cancel = reader::spawn(source, app.clone());
    s.serial_connected = true;
    s.serial_port = Some(port.clone());
    s.serial_cancel = Some(cancel);
    s.user_settings.last_serial = Some(settings::SerialConfig {
        port: port.clone(),
        baud,
    });
    s.user_settings.auto_connect = true;
    if let Err(e) = s.save_settings() {
        log::warn!("Failed to save settings: {e}");
    }
    drop(s);

    app.emit(Event::Serial(SerialConnectionPayload {
        connected: true,
        port: Some(port),
    }));
}

fn open_serial(port: &str, baud: u32) -> Result<Box<dyn serialport::SerialPort>, String> {
    // Validate port exists
    let ports = serialport::available_ports().map_err(|e| e.to_string())?;
    if !ports.iter().any(|p| p.port_name == port) {
        return Err(format!("Port {port} not found"));
    }

    let mut serial_port = serialport::new(port, baud)
        .timeout(Duration::from_millis(100))
        .open()
        .map_err(|e| {
            format!(
                "Failed to open {port}. Another program may be using it, such as the Arduino IDE. {e}"
            )
        })?;

    // Toggle DTR to reset Pico's CDC state (handles stale sessions / crash recovery).
    serial_port.write_data_terminal_ready(false).ok();
    std::thread::sleep(Duration::from_millis(50));
    serial_port
        .write_data_terminal_ready(true)
        .map_err(|e| format!("Failed to set DTR on {port}: {e}"))?;

    // Clear OS buffer. The reader thread does its own warmup flush
    // to discard stale CDC data (see reader::SerialReader::run).
    serial_port.clear(serialport::ClearBuffer::Input).ok();

    Ok(serial_port)
}

pub fn serial_disconnect(app: &Bridge) -> Result<(), String> {
    let state = app.state();
    let _one = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    stop_reader(state);

    // Persist intent: user explicitly disconnected → don't auto-connect on next launch
    {
        let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
        s.user_settings.auto_connect = false;
        if let Err(e) = s.save_settings() {
            log::warn!("Failed to save settings: {e}");
        }
    }

    app.emit(Event::Serial(SerialConnectionPayload {
        connected: false,
        port: None,
    }));

    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialStatus {
    pub connected: bool,
    pub port: Option<String>,
}

pub fn serial_status(app: &Bridge) -> SerialStatus {
    let state = app.state();
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    SerialStatus {
        connected: s.serial_connected,
        port: s.serial_port.clone(),
    }
}

/// Signal the reader thread to stop and clear the serial state.
fn stop_reader(state: &Mutex<AppState>) {
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(cancel) = s.serial_cancel.take() {
        cancel.store(true, Ordering::Relaxed);
        mqtt::link_lost(&mut s);
    }
    s.serial_connected = false;
    s.serial_port = None;
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastSerialConfig {
    pub port: String,
    pub baud: u32,
    pub auto_connect: bool,
}

pub fn get_last_serial(app: &Bridge) -> Option<LastSerialConfig> {
    let state = app.state();
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    s.user_settings
        .last_serial
        .as_ref()
        .map(|sc| LastSerialConfig {
            port: sc.port.clone(),
            baud: sc.baud,
            auto_connect: s.user_settings.auto_connect,
        })
}

/// Store the stops of a stepped lever, or none for even spacing.
pub fn save_calibration(
    axis_index: u8,
    step_thresholds: Vec<i32>,
    hysteresis: i32,
    app: &Bridge,
) -> Result<(), String> {
    let state = app.state();
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    let profile_name = s
        .active_profile
        .as_ref()
        .map(|p| p.name.clone())
        .ok_or_else(|| "No active profile".to_string())?;

    let cal = AxisCalibration {
        step_thresholds,
        hysteresis,
    };
    // Reset stepped state for this axis when calibration changes.
    s.stepped_last_step.remove(&axis_index);
    s.user_settings
        .set_calibration(&profile_name, axis_index, cal);
    s.save_settings()
}
