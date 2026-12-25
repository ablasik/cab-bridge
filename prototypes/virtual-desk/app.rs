//! DragonBridge without its window, and the cable to the desk, which can be bad.
use std::io::{Error, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use dragon_bridge::commands::{bridge, profile, serial};
use dragon_bridge::profile::ProfileDirs;
use dragon_bridge::serial::reader::Link;
use dragon_bridge::serial::wifi::WifiStream;
use dragon_bridge::state::AppState;
use tauri::Manager;
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};

use crate::desk::Desk;
use crate::wait;

pub struct App {
    tauri: tauri::App<MockRuntime>,
    /// Nothing comes through, and nobody is told.
    pub cut: Arc<AtomicBool>,
    /// The app hangs and reads nothing. What the desk sends waits in the buffers.
    pub frozen: Arc<AtomicBool>,
    /// Damage in one of so many reads, 0 = none.
    pub damage: Arc<AtomicU32>,
    settings: std::path::PathBuf,
}

impl App {
    pub fn new(game_port: u16, vehicle: &str) -> Self {
        let dir = std::env::var("VIRTUAL_DESK").unwrap();
        let settings = std::path::PathBuf::from(dir)
            .join(format!("settings-{}-{game_port}", std::process::id()));
        std::fs::create_dir_all(&settings).unwrap();
        let state = AppState {
            mqtt_port: game_port,
            profile_dirs: ProfileDirs {
                user: settings.join("profiles"),
                bundled: dragon_bridge::profile::profiles_dir(),
            },
            settings_dir: settings.clone(),
            ..Default::default()
        };
        let tauri = mock_builder()
            .manage(Mutex::new(state))
            .build(mock_context(noop_assets()))
            .unwrap();
        let app = Self {
            tauri,
            cut: Default::default(),
            frozen: Default::default(),
            damage: Default::default(),
            settings,
        };
        app.choose(vehicle);
        app
    }

    pub fn state(&self) -> MutexGuard<'_, AppState> {
        self.tauri
            .state::<Mutex<AppState>>()
            .inner()
            .lock()
            .unwrap()
    }

    pub fn choose(&self, vehicle: &str) {
        let handle = self.tauri.handle();
        profile::set_active_profile(vehicle.into(), handle.clone(), handle.state()).unwrap();
    }

    pub fn connect_usb(&self, desk: &Desk) {
        let port = serialport::new(desk.usb(), 0).timeout(Duration::from_millis(100));
        let port = port.open_native().unwrap();
        self.attach(Box::new(port), "usb");
    }

    pub fn connect_wifi(&self, desk: &Desk) {
        let key = self.state().user_settings.desk_key.clone().unwrap();
        let stream = Self::knock(desk, &key).unwrap();
        self.attach(Box::new(stream), "wifi");
    }

    /// From the cable to Wi-Fi, with the password that came over the cable.
    pub fn go_wireless(&self, desk: &Desk) {
        self.learned();
        self.disconnect();
        self.connect_wifi(desk);
    }

    /// Port 7070 with some password.
    pub fn knock(desk: &Desk, key: &str) -> Result<WifiStream, String> {
        let socket = TcpStream::connect(("127.0.0.1", desk.stream())).unwrap();
        let mut stream = WifiStream::new(socket).unwrap();
        stream.log_in(key).map(|()| stream)
    }

    /// The password of the desk, as soon as the app has it.
    pub fn learned(&self) -> String {
        let key = || self.state().user_settings.desk_key.clone();
        wait("password of the desk", Duration::from_secs(5), || {
            key().is_some()
        });
        key().unwrap()
    }

    fn attach(&self, inside: Box<dyn Link>, port: &str) {
        let cable = Cable {
            inside,
            cut: self.cut.clone(),
            frozen: self.frozen.clone(),
            damage: self.damage.clone(),
            seen: String::new(),
            random: 1,
        };
        serial::attach(Box::new(cable), port.into(), 115200, self.tauri.handle());
        let start = self.state().controller_state.timestamp;
        wait("frames", Duration::from_secs(5), || {
            self.state().controller_state.timestamp > start
        });
    }

    pub fn disconnect(&self) {
        let handle = self.tauri.handle();
        serial::serial_disconnect(handle.clone(), handle.state()).unwrap();
    }

    /// The app noticed that the controller is gone.
    pub fn wait_lost(&self, limit_ms: u64) -> Duration {
        wait(
            "end of the connection",
            Duration::from_millis(limit_ms),
            || !self.state().serial_connected,
        )
    }

    pub fn wait_game(&self) {
        wait("connection to the game", Duration::from_secs(6), || {
            self.state().mqtt_connected
        });
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // Ends the threads.
        self.disconnect();
        let handle = self.tauri.handle();
        bridge::set_bridge_mode("Disabled".into(), handle.clone(), handle.state()).ok();
        std::fs::remove_dir_all(&self.settings).ok();
    }
}

struct Cable {
    inside: Box<dyn Link>,
    cut: Arc<AtomicBool>,
    frozen: Arc<AtomicBool>,
    damage: Arc<AtomicU32>,
    /// The drive lever in the last frame, for the trace.
    seen: String,
    random: u32,
}

impl Cable {
    /// The same damage in every run.
    fn random(&mut self, below: usize) -> usize {
        self.random = self.random.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.random >> 8) as usize % below.max(1)
    }
}

impl Read for Cable {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        while self.frozen.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let n = self.inside.read(buf)?;
        let text = String::from_utf8_lossy(&buf[..n]);
        for lever in text.split("$A,").skip(1).filter_map(|f| f.split_once(',')) {
            if self.seen != lever.0 {
                self.seen = lever.0.into();
                crate::trace::add(format!("frame: {}", self.seen));
            }
        }
        if self.cut.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
            return Err(Error::from(ErrorKind::TimedOut));
        }
        let damage = self.damage.load(Ordering::Relaxed) as usize;
        if damage == 0 || n == 0 || self.random(damage) != 0 {
            return Ok(n);
        }
        let mut data = buf[..n].to_vec();
        let (at, length) = (self.random(n), 1 + self.random(12));
        match self.random(3) {
            0 => drop(data.drain(at..(at + length).min(n))), // lost
            1 => {
                for byte in &mut data[at..(at + length).min(n)] {
                    *byte = self.random(256) as u8;
                }
            }
            _ => data[at] ^= 1 << self.random(8),
        }
        buf[..data.len()].copy_from_slice(&data);
        Ok(data.len())
    }
}

impl Write for Cable {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.cut.load(Ordering::Relaxed) {
            Ok(buf.len())
        } else {
            self.inside.write(buf)
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inside.flush()
    }
}
