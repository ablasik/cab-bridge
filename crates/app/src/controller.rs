//! What the controller says about itself (src-firmware/firmware/net.cpp).

use serde::{Deserialize, Deserializer, Serialize};

use crate::feels;

/// Where a lever gets its position from: Source in src-firmware/firmware/lever.h.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "u8")]
pub enum Source {
    #[default]
    Off,
    Pot,
    /// A magnet, whose angle starts again at 0 after a turn.
    Angle,
    /// The encoder of a lever module, by the place of the module.
    Module(u8),
    /// Of a newer firmware.
    Unknown,
}

impl From<u8> for Source {
    fn from(number: u8) -> Self {
        match number {
            0 => Self::Off,
            1..=3 => Self::Pot,
            4 => Self::Angle,
            6..14 => Self::Module(number - 6),
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Lever {
    pub source: Source,
    /// The stored positions, as the bits of `LeverPoint`.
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
    /// A driving lever with a motor.
    pub fn is_module_drive(&self) -> bool {
        matches!(self.source, Source::Module(_)) && !self.brake
    }

    /// The Dragon cruise lever has OFF at the low stop, no central detent.
    pub fn cruise_from_stop(&self) -> bool {
        self.is_module_drive() && self.feel == Some(feels::DRAGON_CRUISE)
    }
}

/// `LeverStatus` in src-firmware/firmware/inputs.h.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "u8", into = "u8")]
pub enum LeverStatus {
    Off,
    Ready,
    NoSensor,
    NoMagnet,
    NotCalibrated,
    /// A lever with a motor does not know its angle yet.
    Searching,
    NoPower,
    /// Of a newer firmware.
    Unknown(u8),
}

impl From<u8> for LeverStatus {
    fn from(number: u8) -> Self {
        match number {
            0 => Self::Off,
            1 => Self::Ready,
            2 => Self::NoSensor,
            3 => Self::NoMagnet,
            4 => Self::NotCalibrated,
            5 => Self::Searching,
            6 => Self::NoPower,
            _ => Self::Unknown(number),
        }
    }
}

impl From<LeverStatus> for u8 {
    fn from(status: LeverStatus) -> Self {
        match status {
            LeverStatus::Off => 0,
            LeverStatus::Ready => 1,
            LeverStatus::NoSensor => 2,
            LeverStatus::NoMagnet => 3,
            LeverStatus::NotCalibrated => 4,
            LeverStatus::Searching => 5,
            LeverStatus::NoPower => 6,
            LeverStatus::Unknown(number) => number,
        }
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

impl Config {
    /// The modular desk: `Layout::Platform` in src-firmware/firmware/config.h.
    pub fn is_desk(&self) -> bool {
        self.layout == 1
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Reading {
    pub raw: i32,
    pub status: LeverStatus,
    #[serde(default)]
    pub fault: u32,
    #[serde(default)]
    pub value: Option<i32>,
    /// `MotorState` in src-firmware/firmware/motor.h.
    #[serde(default)]
    pub motor: Option<u32>,
    #[serde(default)]
    pub temperature: Option<f32>,
}

impl Reading {
    /// Its motor gives force and has no fault.
    pub fn is_driven(&self) -> bool {
        const RUNNING: u32 = 3;
        self.motor == Some(RUNNING) && self.fault == 0
    }
}

/// What the driver does on the page of vehicle functions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "u8", into = "u8")]
pub enum VehicleMode {
    #[default]
    List,
    Choose,
    Confirm,
}

impl From<u8> for VehicleMode {
    fn from(number: u8) -> Self {
        match number {
            0 => Self::List,
            1 => Self::Choose,
            _ => Self::Confirm,
        }
    }
}

impl From<VehicleMode> for u8 {
    fn from(mode: VehicleMode) -> Self {
        mode as Self
    }
}

/// A function on the screen of the desk. The desk sends it as an array of its name and value.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "[String; 2]", into = "[String; 2]")]
pub struct VehicleRow {
    pub name: String,
    pub value: String,
}

impl From<[String; 2]> for VehicleRow {
    fn from([name, value]: [String; 2]) -> Self {
        Self { name, value }
    }
}

impl From<VehicleRow> for [String; 2] {
    fn from(row: VehicleRow) -> Self {
        [row.name, row.value]
    }
}

/// The page of vehicle functions on the screen of the desk.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct VehiclePage {
    /// The chosen row, -1 for none.
    pub selected: i32,
    pub mode: VehicleMode,
    pub rows: Vec<VehicleRow>,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "the desk's own JSON, one field for each fact"
)]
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

fn has_bit(mask: u32, lever: usize) -> bool {
    lever < 32 && mask >> lever & 1 != 0
}

impl Live {
    /// A force curve of its own is on this lever.
    pub fn has_custom_curve(&self, lever: usize) -> bool {
        has_bit(self.custom_mask, lever)
    }

    /// A curve is only tried on this lever.
    pub fn has_trial(&self, lever: usize) -> bool {
        has_bit(self.trial_mask, lever)
    }

    /// No game drives the desk and no lever moves by itself.
    pub fn is_idle(&self) -> bool {
        self.playing == Some(false) && self.sweeping != Some(true)
    }

    /// The charger is strong enough for lamps and motors, and nothing pulls a supply down.
    pub fn is_supplied(&self) -> bool {
        self.lamp_supply && !self.supply_fault()
    }

    pub fn supply_fault(&self) -> bool {
        self.weak_five || self.lamp_short
    }
}

/// `FIRMWARE_VERSION` in src-firmware/firmware/app.h: what this app was made for.
pub const DESK_FIRMWARE: &str = "3.3.0";

/// A version as it can be compared.
pub fn version_parts(version: &str) -> [u32; 3] {
    let mut numbers = version.split('.').map(|n| n.parse().unwrap_or(0));
    std::array::from_fn(|_| numbers.next().unwrap_or(0))
}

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
    live.filter(|l| config.is_desk() && l.revision == config.revision)
        .and_then(fault)
        .or_else(|| version_problem(&config.version))
}

fn fault(live: &Live) -> Option<Problem> {
    let find = |status| live.levers.iter().position(|l| l.status == status);
    if !live.power_board {
        Some(Problem::PowerBoard)
    } else if live.supply_fault() {
        Some(Problem::SupplyFault)
    } else if !live.lamp_supply {
        Some(Problem::WeakCharger)
    } else if find(LeverStatus::Searching).is_some() {
        Some(Problem::Searching)
    } else if find(LeverStatus::NoSensor).is_some() {
        Some(Problem::NoSensor)
    } else if let Some(lever) = find(LeverStatus::NotCalibrated) {
        Some(Problem::Calibrate(lever))
    } else {
        live.levers
            .iter()
            .any(|l| l.fault != 0)
            .then_some(Problem::MotorFault)
    }
}

fn version_problem(firmware: &str) -> Option<Problem> {
    match version_parts(firmware).cmp(&version_parts(DESK_FIRMWARE)) {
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

    /// The service report shows what the desk said, also what this app does not know yet.
    #[test]
    fn a_reading_is_written_as_the_desk_sent_it() {
        for status in 0..=9 {
            assert_eq!(u8::from(LeverStatus::from(status)), status);
        }
        let page = r#"{"selected":0,"mode":2,"rows":[["Heating","On"]]}"#;
        let read: VehiclePage = serde_json::from_str(page).unwrap();
        assert_eq!(read.mode, VehicleMode::Confirm);
        assert_eq!(read.rows[0].name, "Heating");
        assert_eq!(serde_json::to_string(&read).unwrap(), page);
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
