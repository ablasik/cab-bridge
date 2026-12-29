use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::error::{Error, Result};
use crate::events::{Event, SerialConnectionPayload};
use crate::models::AxisCalibration;
use crate::mqtt;
use crate::serial::{reader, wifi};
use crate::settings;
use crate::state::Bridge;

pub fn list_serial_ports() -> Result<Vec<String>> {
    let ports = serialport::available_ports().map_err(Error::Ports)?;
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

/// Looking up a controller on Wi-Fi can take seconds: not for the thread of the window.
pub fn serial_connect(port: String, baud: u32, app: &Bridge) -> Result {
    let _one = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    // Disconnect existing connection first
    stop_reader(app);

    let source: Box<dyn reader::Link> = if port == wifi::HOST {
        let key = app.lock().user_settings.desk_key.clone();
        Box::new(wifi::connect(key.as_deref())?)
    } else {
        Box::new(open_serial(&port, baud)?)
    };

    attach(source, port, baud, app)
}

/// Read the controller on an open link from now on.
pub fn attach(source: Box<dyn reader::Link>, port: String, baud: u32, app: &Bridge) -> Result {
    // Update state and persist for auto-reconnect. Locked first: a reader that fails at once has to find itself here.
    let mut s = app.lock();
    let cancel = reader::spawn(source, app.clone()).map_err(Error::Reader)?;
    s.serial_connected = true;
    s.serial_port = Some(port.clone());
    s.serial_cancel = Some(cancel);
    s.user_settings.last_serial = Some(settings::SerialConfig {
        port: port.clone(),
        baud,
    });
    s.user_settings.auto_connect = true;
    s.try_save_settings();
    drop(s);

    app.emit(Event::Serial(SerialConnectionPayload {
        connected: true,
        port: Some(port),
    }));
    Ok(())
}

fn open_serial(port: &str, baud: u32) -> Result<Box<dyn serialport::SerialPort>> {
    // Validate port exists
    let ports = serialport::available_ports().map_err(Error::Ports)?;
    if !ports.iter().any(|p| p.port_name == port) {
        return Err(Error::NoPort(port.into()));
    }

    let mut serial_port = serialport::new(port, baud)
        .timeout(Duration::from_millis(100))
        .open()
        .map_err(|source| Error::Open {
            port: port.into(),
            source,
        })?;

    // Toggle DTR to reset Pico's CDC state (handles stale sessions / crash recovery).
    serial_port.write_data_terminal_ready(false).ok();
    std::thread::sleep(Duration::from_millis(50));
    serial_port
        .write_data_terminal_ready(true)
        .map_err(|source| Error::Dtr {
            port: port.into(),
            source,
        })?;

    // Clear OS buffer. The reader thread does its own warmup flush
    // to discard stale CDC data (see reader::SerialReader::run).
    serial_port.clear(serialport::ClearBuffer::Input).ok();

    Ok(serial_port)
}

pub fn serial_disconnect(app: &Bridge) -> Result {
    let _one = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    stop_reader(app);

    // Persist intent: user explicitly disconnected → don't auto-connect on next launch
    {
        let mut s = app.lock();
        s.user_settings.auto_connect = false;
        s.try_save_settings();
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
    let s = app.lock();
    SerialStatus {
        connected: s.serial_connected,
        port: s.serial_port.clone(),
    }
}

/// Signal the reader thread to stop and clear the serial state.
fn stop_reader(app: &Bridge) {
    let mut s = app.lock();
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
    let s = app.lock();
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
pub fn save_calibration(axis_index: u8, stops: AxisCalibration, app: &Bridge) -> Result {
    let mut s = app.lock();
    let profile_name = s
        .active_profile
        .as_ref()
        .map(|p| p.name.clone())
        .ok_or(Error::NoActiveProfile)?;

    // Reset stepped state for this axis when calibration changes.
    s.stepped_last_step.remove(&axis_index);
    s.user_settings
        .set_calibration(&profile_name, axis_index, stops);
    s.save_settings()
}
