use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::events::SerialConnectionPayload;
use crate::models::AxisCalibration;
use crate::mqtt;
use crate::serial::{reader, wifi};
use crate::settings;
use crate::state::AppState;

#[tauri::command]
pub fn list_serial_ports() -> Result<Vec<String>, String> {
    let ports = serialport::available_ports().map_err(|e| e.to_string())?;
    Ok(ports.into_iter().map(|p| p.port_name).collect())
}

/// The port of the only Raspberry Pi that is plugged in. macOS lists each one twice.
#[tauri::command]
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
#[tauri::command(async)]
pub fn serial_connect(
    port: String,
    baud: u32,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    let _one = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    // Disconnect existing connection first
    stop_reader(&state);

    let source: Box<dyn reader::Link> = if port == wifi::HOST {
        let key = {
            let s = state.lock().unwrap_or_else(|e| e.into_inner());
            s.user_settings.desk_key.clone()
        };
        Box::new(wifi::connect(key.as_deref())?)
    } else {
        Box::new(open_serial(&port, baud)?)
    };

    attach(source, port, baud, &app);
    Ok(())
}

/// Read the controller on an open link from now on.
pub fn attach<R: Runtime>(
    source: Box<dyn reader::Link>,
    port: String,
    baud: u32,
    app: &AppHandle<R>,
) {
    let state = app.state::<Mutex<AppState>>();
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

    let _ = app.emit(
        "serial-connection",
        SerialConnectionPayload {
            connected: true,
            port: Some(port),
        },
    );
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

#[tauri::command(async)]
pub fn serial_disconnect<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    let _one = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    stop_reader(&state);

    // Persist intent: user explicitly disconnected → don't auto-connect on next launch
    {
        let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
        s.user_settings.auto_connect = false;
        if let Err(e) = s.save_settings() {
            log::warn!("Failed to save settings: {e}");
        }
    }

    let _ = app.emit(
        "serial-connection",
        SerialConnectionPayload {
            connected: false,
            port: None,
        },
    );

    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialStatus {
    pub connected: bool,
    pub port: Option<String>,
}

#[tauri::command]
pub fn serial_status(state: State<'_, Mutex<AppState>>) -> SerialStatus {
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    SerialStatus {
        connected: s.serial_connected,
        port: s.serial_port.clone(),
    }
}

/// Signal the reader thread to stop and clear the serial state.
fn stop_reader(state: &State<'_, Mutex<AppState>>) {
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

#[tauri::command]
pub fn get_last_serial(state: State<'_, Mutex<AppState>>) -> Option<LastSerialConfig> {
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

#[tauri::command]
#[allow(clippy::too_many_arguments)] // flat args are the IPC contract
pub fn save_calibration(
    axis_index: u8,
    top: i32,
    bottom: i32,
    center: i32,
    deadzone: f64,
    step_thresholds: Option<Vec<i32>>,
    hysteresis: Option<i32>,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    let profile_name = s
        .active_profile
        .as_ref()
        .map(|p| p.name.clone())
        .ok_or_else(|| "No active profile".to_string())?;

    let cal = AxisCalibration {
        top,
        bottom,
        center,
        deadzone: deadzone.clamp(0.0, 0.10),
        step_thresholds: step_thresholds.unwrap_or_default(),
        hysteresis: hysteresis.unwrap_or(0),
    };
    // Reset stepped state for this axis when calibration changes.
    s.stepped_last_step.remove(&axis_index);
    s.user_settings
        .set_calibration(&profile_name, axis_index, cal);
    s.save_settings()
}
