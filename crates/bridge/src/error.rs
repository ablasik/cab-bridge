//! What can go wrong here. The window has its own words for each of these, in crates/app/src/errors.rs.

use std::io;
use std::path::PathBuf;

use crate::models::ControlType;

pub type Result<T = ()> = std::result::Result<T, BridgeError>;

#[derive(Debug, thiserror::Error)]
pub enum BridgeError {
    #[error("Controller not connected")]
    NotConnected,
    #[error("The serial ports cannot be listed")]
    Ports(#[source] serialport::Error),
    #[error("Port {0} not found")]
    NoPort(String),
    #[error("Failed to open {port}")]
    Open {
        port: String,
        source: serialport::Error,
    },
    #[error("Failed to set DTR on {port}")]
    Dtr {
        port: String,
        source: serialport::Error,
    },
    #[error("The reader of the controller did not start")]
    Reader(#[source] io::Error),
    #[error("A lost controller did not come back")]
    NotReconnected(#[source] Box<Self>),

    /// The computer does not know the password of the desk yet.
    #[error("The desk needs the DATA cable once before Wi-Fi works")]
    NeedsCable,
    #[error("The firmware of the desk is too old for Wi-Fi")]
    OldFirmware,
    #[error("Another computer is connected to the desk")]
    Busy,
    #[error("Controller not found on Wi-Fi")]
    NotOnWifi(#[source] io::Error),
    #[error("Controller does not answer on Wi-Fi")]
    WifiSilent(#[source] io::Error),

    #[error("Controller settings are not reachable")]
    Unreachable(#[source] io::Error),
    #[error("The controller gave an odd answer")]
    Answer(#[source] serde_json::Error),
    #[error("The desk refused: {0}")]
    Refused(Refusal),
    #[error("Invalid curve")]
    InvalidCurve,
    #[error("A curve is kept in a JSON file")]
    NotJson,

    #[error("No active profile")]
    NoActiveProfile,
    #[error("Profile '{0}' not found")]
    NoProfile(String),
    #[error("A profile named '{0}' already exists")]
    ProfileExists(String),
    #[error("There is no game '{0}'")]
    NoGame(String),
    /// The controls would reach a game that does not know them.
    #[error("Profile '{0}' belongs to another game")]
    OtherGame(String),
    #[error("A bundled profile cannot be deleted")]
    Bundled,
    #[error("Faults in the profile: {}", listed(.0))]
    Faulty(Vec<Fault>),
    #[error("Failed to read {path}")]
    Read { path: PathBuf, source: io::Error },
    #[error("Parse error in {path}")]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("The own profile {path} is not used")]
    DamagedVehicle {
        path: PathBuf,
        #[source]
        cause: Box<Self>,
    },
    #[error("Failed to save")]
    Save(#[source] io::Error),
    #[error("Failed to delete")]
    Delete(#[source] io::Error),
    #[error("Failed to export")]
    Export(#[source] io::Error),
    #[error("Failed to save the settings")]
    SaveSettings(#[source] io::Error),
}

impl BridgeError {
    /// Whether the desk refused the connection until something is done with the cable. Trying again does not help.
    pub fn needs_cable(&self) -> bool {
        matches!(self, Self::NeedsCable | Self::OldFirmware)
    }

    /// All of it in one line.
    pub fn full(&self) -> String {
        match self.causes() {
            cause if cause.is_empty() => self.to_string(),
            cause => format!("{self}: {cause}"),
        }
    }

    /// The causes below it, nearest first. Empty when the message says all of it.
    pub fn causes(&self) -> String {
        let first = std::error::Error::source(self);
        let causes = std::iter::successors(first, |e| e.source());
        let causes: Vec<_> = causes.map(ToString::to_string).collect();
        causes.join(": ")
    }
}

fn listed(faults: &[Fault]) -> String {
    let faults: Vec<_> = faults.iter().map(ToString::to_string).collect();
    faults.join("; ")
}

/// Why the desk did not do it, in the words of the firmware.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("Close the game first: this changes what the lever does.")]
    GameRuns,
    #[error("The settings of the desk have just changed. Try again.")]
    Changed,
    #[error("Reload settings")]
    Stale,
    #[error("Drive not ready")]
    DriveNotReady,
    #[error("Unknown lever")]
    UnknownLever,
    #[error("Wrong lever")]
    WrongLever,
    #[error("Invalid curve")]
    InvalidCurve,
    #[error("Lamp test unavailable")]
    NoLampTest,
    #[error("This lever does not use a manual neutral point.")]
    NoManualNeutral,
    #[error("Store both end stops before neutral.")]
    MissingStops,
    #[error("Neutral is too close to an end stop.")]
    NeutralAtStop,
    #[error("Check the sensor and store both hard stops again.")]
    Travel,
    #[error("The lever sensor does not answer")]
    SensorSilent,
    #[error("The neutral zone is 0 to 15 %")]
    NeutralZone,
    #[error("The emergency brake zone is 0 to 25 %")]
    EmergencyZone,
    #[error("The settings could not be stored. Try again.")]
    NotStored,
    /// Of another firmware, or what this app never asks for.
    #[error("{0}")]
    Other(String),
}

impl Refusal {
    const KNOWN: [Self; 16] = [
        Self::GameRuns,
        Self::Changed,
        Self::Stale,
        Self::DriveNotReady,
        Self::UnknownLever,
        Self::WrongLever,
        Self::InvalidCurve,
        Self::NoLampTest,
        Self::NoManualNeutral,
        Self::MissingStops,
        Self::NeutralAtStop,
        Self::Travel,
        Self::SensorSilent,
        Self::NeutralZone,
        Self::EmergencyZone,
        Self::NotStored,
    ];

    pub fn of(text: String) -> Self {
        let mut known = Self::KNOWN.into_iter();
        known
            .find(|r| r.to_string() == text)
            .unwrap_or(Self::Other(text))
    }
}

/// What a profile lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Axis,
    Button,
    Led,
    Gauge,
    ScreenControl,
}

impl std::fmt::Display for Item {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Axis => "Axis",
            Self::Button => "Button",
            Self::Led => "LED",
            Self::Gauge => "Gauge",
            Self::ScreenControl => "Screen control",
        })
    }
}

/// Why a profile cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    #[error("Profile name is required")]
    NoName,
    #[error("Locomotive required")]
    NoLocomotive,
    #[error("Profile must have at least 1 axis or button")]
    Empty,
    #[error("{item}: {most} allowed, found {found}")]
    TooMany {
        item: Item,
        most: usize,
        found: usize,
    },
    /// `number` is the index, or the place in the list where there is none.
    #[error("{item} {number} needs a name")]
    Unnamed { item: Item, number: usize },
    #[error("Duplicate index: {item} {index}")]
    SameIndex { item: Item, index: u8 },
    #[error("{item} '{name}' needs an index below {most}")]
    HighIndex {
        item: Item,
        name: String,
        most: usize,
    },
    #[error("Duplicate axis topic: {0}")]
    SameTopic(String),
    #[error("Axis '{0}' has its neutral position outside the travel")]
    NeutralOutside(String),
    #[error("Axis '{0}' never reaches 0, so it needs its neutral position")]
    NeverZero(String),
    #[error("Axis '{0}' gives power, so it needs its neutral position")]
    NoZero(String),
    #[error("Axis '{0}' needs one stepValue for each label")]
    StepValues(String),
    #[error("The values of '{0}' need to go up, because the vehicle tells the highest one")]
    Unordered(String),
    #[error("'{0}' needs a minimum below its maximum")]
    NoSpan(String),
    #[error("A topic must not contain + or #: {0}")]
    Wildcard(String),
    #[error("Conflicting LED thresholds for {0}")]
    Thresholds(String),
    #[error("LED '{0}' needs a threshold from 0 to 1")]
    Threshold(String),
    #[error("LED '{0}' is in a button that does not exist")]
    NoSuchButton(String),
    #[error("Gauge '{0}' can have 4 decimals at most")]
    Decimals(String),
    #[error("Screen control '{name}' is not valid: type '{kind}' with {options} options")]
    Options {
        name: String,
        kind: ControlType,
        options: usize,
    },
    #[error("The name '{name}' is longer than {most} letters")]
    LongName { name: String, most: usize },
}

/// What a profile works without, but probably not as it was meant.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Doubt {
    #[error("Stepped axis '{0}' has no stepLabels")]
    NoStepLabels(String),
    #[error("No lever has the role 'drive', so nothing holds the power back")]
    NoDrive,
    #[error("Axis '{0}' gives power in the middle of its travel, because it has no 'neutral'")]
    PowerInTheMiddle(String),
    #[error("Two lamps have the index {0}")]
    SameLamp(u8),
    #[error("'{0}' has no MQTT topic")]
    NoTopic(String),
    #[error("'{name}' needs a full MQTT topic (category/field), found '{topic}'")]
    BareTopic { name: String, topic: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The desk tells its reason as text, so both sides have to know the same words.
    #[test]
    fn every_refusal_is_one_of_the_firmware() {
        let firmware = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../firmware/src");
        let read = |name| std::fs::read_to_string(firmware.join(name)).unwrap();
        let source = ["web.rs", "web/api.rs", "config.rs"].map(read).concat();
        for refusal in Refusal::KNOWN {
            let text = refusal.to_string();
            assert!(source.contains(&format!("\"{text}\"")), "{text}");
            assert_eq!(Refusal::of(text), refusal);
        }
        assert_eq!(Refusal::of("x".into()), Refusal::Other("x".into()));
    }

    #[test]
    fn a_cause_goes_down_to_the_last_one() {
        let lost = BridgeError::WifiSilent(io::Error::other("no data"));
        assert_eq!(lost.causes(), "no data");
        let given_up = BridgeError::NotReconnected(Box::new(lost));
        assert_eq!(
            given_up.causes(),
            "Controller does not answer on Wi-Fi: no data"
        );
        assert_eq!(BridgeError::Busy.causes(), "");
        assert_eq!(
            BridgeError::Busy.full(),
            "Another computer is connected to the desk"
        );
    }
}
