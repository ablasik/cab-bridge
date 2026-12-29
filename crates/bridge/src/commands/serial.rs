use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serialport::SerialPort as _;

use crate::error::{BridgeError, Result};
use crate::events::{Event, SerialConnectionPayload};
use crate::models::AxisCalibration;
use crate::mqtt;
use crate::serial::{reader, wifi};
use crate::settings;
use crate::state::{AppState, Bridge};

/// # Errors
///
/// Fails when the system cannot list its serial ports.
pub fn list_serial_ports() -> Result<Vec<String>> {
    let ports = serialport::available_ports().map_err(BridgeError::Ports)?;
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
///
/// # Errors
///
/// Fails when the port or the desk on Wi-Fi cannot be opened, or the reader does not start.
pub fn serial_connect(port: String, baud: u32, app: &Bridge) -> Result {
    let _one = CHANGING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Disconnect existing connection first
    stop_reader(app);

    let key = app.lock().user_settings.desk_key.clone();
    let source = open(&port, baud, key.as_deref())?;
    attach(source, port, baud, app)
}

/// Looks for a lost controller without holding up what the driver does meanwhile. `wanted` is asked again once the port is open.
///
/// # Errors
///
/// Like [`serial_connect`].
pub fn serial_reconnect(
    port: String,
    baud: u32,
    app: &Bridge,
    wanted: impl FnOnce() -> bool,
) -> Result {
    let key = app.lock().user_settings.desk_key.clone();
    let source = open(&port, baud, key.as_deref())?;
    let _one = CHANGING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !wanted() {
        return Ok(());
    }
    stop_reader(app);
    attach(source, port, baud, app)
}

fn open(port: &str, baud: u32, key: Option<&str>) -> Result<Box<dyn reader::Link>> {
    Ok(if port == wifi::HOST {
        Box::new(wifi::connect(key)?)
    } else {
        Box::new(open_serial(port, baud)?)
    })
}

/// Read the controller on an open link from now on.
///
/// # Errors
///
/// Fails when the reader thread does not start.
pub fn attach(source: Box<dyn reader::Link>, port: String, baud: u32, app: &Bridge) -> Result {
    // Update state and persist for auto-reconnect. Locked first: a reader that fails at once has to find itself here.
    let mut s = app.lock();
    let cancel = reader::spawn(source, app.clone()).map_err(BridgeError::Reader)?;
    s.serial_connected = true;
    s.serial_port = Some(port.clone());
    s.serial_cancel = Some(cancel);
    s.user_settings.last_serial = Some(settings::SerialConfig {
        port: port.clone(),
        baud,
    });
    s.user_settings.auto_connect = true;
    s.try_save_settings();
    // Under the lock, or the news of a reader that fails at once could come first.
    app.emit(&Event::Serial(SerialConnectionPayload {
        connected: true,
        port: Some(port),
    }));
    drop(s);
    Ok(())
}

/// The port as this system has it: `SerialPort` does not give the file that [`never_block`] needs.
#[cfg(unix)]
type Port = serialport::TTYPort;
#[cfg(windows)]
type Port = serialport::COMPort;

/// A controller that does not read must not stop the reader, or the game would keep the last lever: serialport waits only until
/// there is some room, and then writes everything, however long that takes. Reading waits by itself before. Windows has a timeout.
#[cfg(unix)]
fn never_block(port: &Port) {
    use std::os::fd::AsRawFd as _;
    let file = port.as_raw_fd();
    // SAFETY: the port is open for as long as it is borrowed, and both commands only read or set its flags.
    let done = unsafe {
        let flags = libc::fcntl(file, libc::F_GETFL);
        flags != -1 && libc::fcntl(file, libc::F_SETFL, flags | libc::O_NONBLOCK) != -1
    };
    if !done {
        let e = std::io::Error::last_os_error();
        tracing::warn!(cause = %e, "Writing to the controller may block");
    }
}

fn open_serial(port: &str, baud: u32) -> Result<Port> {
    // Validate port exists
    let ports = serialport::available_ports().map_err(BridgeError::Ports)?;
    if !ports.iter().any(|p| p.port_name == port) {
        return Err(BridgeError::NoPort(port.into()));
    }

    let mut serial_port = serialport::new(port, baud)
        .timeout(Duration::from_millis(100))
        .open_native()
        .map_err(|source| BridgeError::Open {
            port: port.into(),
            source,
        })?;

    #[cfg(unix)]
    never_block(&serial_port);

    // Toggle DTR to reset Pico's CDC state (handles stale sessions / crash recovery).
    if let Err(e) = serial_port.write_data_terminal_ready(false) {
        tracing::warn!(cause = %e, "The controller was not reset");
    }
    std::thread::sleep(Duration::from_millis(50));
    serial_port
        .write_data_terminal_ready(true)
        .map_err(|source| BridgeError::Dtr {
            port: port.into(),
            source,
        })?;

    // Clear OS buffer. The reader thread does its own warmup flush
    // to discard stale CDC data (see reader::SerialReader::run).
    if let Err(e) = serial_port.clear(serialport::ClearBuffer::Input) {
        tracing::warn!(cause = %e, "Old data of the controller was not thrown away");
    }

    Ok(serial_port)
}

pub fn serial_disconnect(app: &Bridge) {
    // Persist intent: user explicitly disconnected → don't auto-connect on next launch
    close(app, |s| {
        s.user_settings.auto_connect = false;
        s.try_save_settings();
    });
}

/// Closes the port to open it again: the next launch still connects by itself.
pub fn serial_close(app: &Bridge) {
    close(app, |_| {});
}

fn close(app: &Bridge, also: impl FnOnce(&mut AppState)) {
    let _one = CHANGING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    stop_reader(app);
    also(&mut app.lock());
    app.emit(&Event::Serial(SerialConnectionPayload {
        connected: false,
        port: None,
    }));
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
///
/// # Errors
///
/// Fails when no profile is active or the settings cannot be written.
pub fn save_calibration(axis_index: u8, stops: AxisCalibration, app: &Bridge) -> Result {
    let mut s = app.lock();
    let profile_name = s
        .active_profile
        .as_ref()
        .map(|p| p.name.clone())
        .ok_or(BridgeError::NoActiveProfile)?;

    // Reset stepped state for this axis when calibration changes.
    s.stepped_last_step.remove(&axis_index);
    s.user_settings
        .set_calibration(&profile_name, axis_index, stops);
    s.save_settings()
}
