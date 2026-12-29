//! What the controller says about itself (src-firmware/firmware/net.cpp).

use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Debug, Deserialize)]
pub struct Lever {
    pub source: u8,
    /// Bits of the stored positions: 1 low end, 2 neutral, 4 high end.
    #[serde(default)]
    pub points: u8,
    #[serde(default)]
    pub zone: f64,
    #[serde(default)]
    pub emergency: f64,
    pub low: i32,
    #[serde(default)]
    pub neutral: i32,
    pub high: i32,
    #[serde(deserialize_with = "flag")]
    pub brake: bool,
    #[serde(default)]
    pub feel: Option<u8>,
    #[serde(default)]
    pub strength: Option<u8>,
    #[serde(default)]
    pub damping: Option<u8>,
}

impl Lever {
    /// The Dragon cruise lever has OFF at the low stop, no central detent.
    pub fn cruise_from_stop(&self) -> bool {
        (6..14).contains(&self.source) && !self.brake && self.feel == Some(4)
    }
}

fn flag<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    u8::deserialize(d).map(|n| n == 1)
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    /// Grows with every change of the settings. Older firmware does not say.
    #[serde(default)]
    pub revision: Option<u32>,
    #[serde(default)]
    pub board: String,
    pub version: String,
    #[serde(default)]
    pub gamepad: Option<u8>,
    pub layout: u8,
    pub levers: Vec<Lever>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Reading {
    pub raw: i32,
    pub status: u8,
    #[serde(default)]
    pub fault: u32,
    #[serde(default)]
    pub value: Option<i32>,
    #[serde(default)]
    pub motor: Option<u32>,
    #[serde(default)]
    pub temperature: Option<f32>,
}

/// The page of vehicle functions on the screen of the desk.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct VehiclePage {
    pub selected: i32,
    pub mode: u8,
    /// Names with their values.
    pub rows: Vec<(String, String)>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    #[serde(default)]
    pub revision: Option<u32>,
    pub levers: Vec<Reading>,
    /// Bits of the levers with a force curve of their own, and of those that only try one.
    #[serde(default)]
    pub custom_mask: u32,
    #[serde(default)]
    pub trial_mask: u32,
    #[serde(default)]
    pub vehicle: Option<VehiclePage>,
    #[serde(default)]
    pub playing: Option<bool>,
    #[serde(default)]
    pub sweeping: Option<bool>,
    /// The voltage of the charger.
    #[serde(default)]
    pub port_mv: Option<u32>,
    #[serde(default)]
    pub lamp_volts: Option<bool>,
    #[serde(default)]
    pub lost: Option<u32>,
    #[serde(default)]
    pub menu_turn: i32,
    #[serde(default)]
    pub light_turn: i32,
    #[serde(default)]
    pub knob_push: u8,
    #[serde(default)]
    pub weak_five: bool,
    #[serde(default)]
    pub lamp_short: bool,
    /// Commanded lamps by button number, a bit mask in hex.
    #[serde(default)]
    pub lights: Option<String>,
    /// The charger has 20 V and 1.5 A, for lamps and motors.
    pub lamp_supply: bool,
    /// The USB-C controller of the desk answers. Firmware before 2.1.0 does not say.
    #[serde(default = "yes")]
    pub power_board: bool,
}

/// FIRMWARE_VERSION in src-firmware/firmware/app.h: what this app was made for.
pub const DESK_FIRMWARE: &str = "3.3.0";
/// Layout::Platform in src-firmware/firmware/config.h.
const DESK_LAYOUT: u8 = 1;

/// LeverStatus in src-firmware/firmware/inputs.h.
pub const OK: u8 = 1;
const NO_SENSOR: u8 = 2;
pub const NOT_CALIBRATED: u8 = 4;
/// A lever with a motor does not know its angle yet.
const SEARCHING: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Unreachable,
    PowerBoard,
    SupplyFault,
    WeakCharger,
    Searching,
    NoSensor,
    Calibrate(usize),
    MotorFault,
    OldFirmware,
    OldApp,
}

/// What is wrong with a connected desk. A lever that moves by itself comes before one that does not work.
pub fn problem(config: Option<&Config>, live: Option<&Live>, failed: bool) -> Option<Problem> {
    if failed {
        return Some(Problem::Unreachable);
    }
    let config = config?;
    live.filter(|l| config.layout == DESK_LAYOUT && l.revision == config.revision)
        .and_then(fault)
        .or_else(|| version_problem(&config.version))
}

fn fault(live: &Live) -> Option<Problem> {
    let find = |status| live.levers.iter().position(|l| l.status == status);
    if !live.power_board {
        Some(Problem::PowerBoard)
    } else if live.lamp_short || live.weak_five {
        Some(Problem::SupplyFault)
    } else if !live.lamp_supply {
        Some(Problem::WeakCharger)
    } else if find(SEARCHING).is_some() {
        Some(Problem::Searching)
    } else if find(NO_SENSOR).is_some() {
        Some(Problem::NoSensor)
    } else if let Some(lever) = find(NOT_CALIBRATED) {
        Some(Problem::Calibrate(lever))
    } else {
        live.levers
            .iter()
            .any(|l| l.fault != 0)
            .then_some(Problem::MotorFault)
    }
}

fn version_problem(firmware: &str) -> Option<Problem> {
    let parts = |v: &str| -> [u32; 3] {
        let mut numbers = v.split('.').map(|n| n.parse().unwrap_or(0));
        std::array::from_fn(|_| numbers.next().unwrap_or(0))
    };
    match parts(firmware).cmp(&parts(DESK_FIRMWARE)) {
        std::cmp::Ordering::Less => Some(Problem::OldFirmware),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(Problem::OldApp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"{"board":"Pico 2 W","version":"3.3.0","revision":7,"layout":1,"levers":[
        {"source":6,"points":7,"low":0,"neutral":8192,"high":16383,"zone":4,"emergency":0,"brake":0,"feel":4}]}"#;
    const LIVE: &str =
        r#"{"revision":7,"lampSupply":true,"levers":[{"raw":1,"status":1},{"raw":1,"status":4}]}"#;

    #[test]
    fn the_app_knows_the_firmware_it_comes_with() {
        let header = include_str!("../../../src-firmware/firmware/app.h");
        assert!(header.contains(&format!("FIRMWARE_VERSION \"{DESK_FIRMWARE}\"")));
        assert_eq!(version_problem(DESK_FIRMWARE), None);
        assert_eq!(version_problem("2.9.9"), Some(Problem::OldFirmware));
        assert_eq!(version_problem("3.10.0"), Some(Problem::OldApp));
    }

    #[test]
    fn the_worst_problem_comes_first() {
        let mut config: Config = serde_json::from_str(CONFIG).unwrap();
        let mut live: Live = serde_json::from_str(LIVE).unwrap();
        assert!(config.levers[0].cruise_from_stop());
        assert_eq!(
            problem(Some(&config), Some(&live), false),
            Some(Problem::Calibrate(1))
        );
        live.lamp_supply = false;
        assert_eq!(
            problem(Some(&config), Some(&live), false),
            Some(Problem::WeakCharger)
        );
        // An answer from before a change of the settings says nothing.
        live.revision = Some(6);
        assert_eq!(problem(Some(&config), Some(&live), false), None);
        config.version = "3.2.9".into();
        assert_eq!(
            problem(Some(&config), None, false),
            Some(Problem::OldFirmware)
        );
        config.version = "3.10.0".into();
        assert_eq!(problem(Some(&config), None, false), Some(Problem::OldApp));
    }
}
