//! CabBridge without its window, and the cable to the desk, which can be bad.
use std::io::{Error, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, MutexGuard};
use std::time::Duration;

use cab_bridge::commands::{bridge, profile, serial};
use cab_bridge::models::Game;
use cab_bridge::profile::ProfileDirs;
use cab_bridge::serial::reader::Link;
use cab_bridge::serial::wifi::WifiStream;
use cab_bridge::state::{AppState, Bridge};

use crate::desk::Desk;
use crate::wait;

pub struct App {
    pub bridge: Bridge,
    /// Nothing comes through, and nobody is told.
    pub cut: Arc<AtomicBool>,
    /// The app hangs and reads nothing. What the desk sends waits in the buffers.
    pub frozen: Arc<AtomicBool>,
    /// Damage in one of so many reads, 0 = none.
    pub damage: Arc<AtomicU32>,
    pub settings: std::path::PathBuf,
}

impl App {
    pub fn new(game_port: u16, vehicle: &str) -> Self {
        let dir = std::env::var("VIRTUAL_DESK").unwrap();
        let settings = std::path::PathBuf::from(dir)
            .join(format!("settings-{}-{game_port}", std::process::id()));
        std::fs::create_dir_all(&settings).unwrap();
        let simrail = include_str!("../../../../profiles/games/simrail.json");
        let mut game: Game = serde_json::from_str(simrail).unwrap();
        game.port = game_port;
        let state = AppState {
            game,
            profile_dirs: ProfileDirs {
                user: settings.join("profiles"),
                bundled: cab_bridge::profile::profiles_dir(),
            },
            settings_dir: settings.clone(),
            ..Default::default()
        };
        let bridge = Bridge::new(state);
        let app = Self {
            bridge,
            cut: Arc::default(),
            frozen: Arc::default(),
            damage: Arc::default(),
            settings,
        };
        app.choose(vehicle);
        app
    }

    pub fn state(&self) -> MutexGuard<'_, AppState> {
        self.bridge.lock()
    }

    pub fn choose(&self, vehicle: &str) {
        profile::set_active_profile(vehicle, &self.bridge).unwrap();
    }

    pub fn connect_usb(&self, desk: &Desk) {
        let port = desk.open_usb(Duration::from_millis(100));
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

    /// Logs in on the stream port of the desk with a password.
    pub fn knock(desk: &Desk, key: &str) -> cab_bridge::error::Result<WifiStream> {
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
            cut: Arc::clone(&self.cut),
            frozen: Arc::clone(&self.frozen),
            damage: Arc::clone(&self.damage),
            seen: String::new(),
            random: 1,
        };
        serial::attach(Box::new(cable), port.into(), 115_200, &self.bridge).unwrap();
        let start = self.state().controller_state.timestamp;
        wait("frames", Duration::from_secs(5), || {
            self.state().controller_state.timestamp > start
        });
    }

    pub fn disconnect(&self) {
        serial::serial_disconnect(&self.bridge);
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
        // The test is over: what cannot be switched off or removed changes no result.
        bridge::set_bridge_mode(cab_bridge::settings::BridgeMode::Disabled, &self.bridge);
        drop(std::fs::remove_dir_all(&self.settings));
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
        self.random = self
            .random
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.random >> 8) as usize % below.max(1)
    }
}

impl Read for Cable {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        while self.frozen.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let n = self.inside.read(buf)?;
        // Without the cable a serial port fails. The socket that stands for it on Windows just ends.
        if cfg!(windows) && n == 0 {
            return Err(ErrorKind::BrokenPipe.into());
        }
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
