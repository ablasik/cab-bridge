use serde::{Deserialize, Serialize};

use super::LampRole;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedMapping {
    pub index: u8,
    pub name: String,
    pub mqtt_topic: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<LampRole>,
    #[serde(default = "default_threshold")]
    pub threshold: f64,
    #[serde(default)]
    pub color: LampColor,
    /// Index of the button with this lamp in it, on hardware with lit buttons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<u8>,
}

impl LedMapping {
    pub fn is(&self, role: LampRole) -> bool {
        self.role.or_else(|| LampRole::named(&self.mqtt_topic)) == Some(role)
    }
}

fn default_threshold() -> f64 {
    0.5
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LampColor {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    /// Also for a colour that nobody knows.
    #[default]
    #[serde(other)]
    White,
}

impl LampColor {
    /// How the desk is told (crates/firmware/src/telemetry.rs).
    pub fn letter(self) -> char {
        match self {
            Self::Red => 'r',
            Self::Orange => 'o',
            Self::Yellow => 'y',
            Self::Green => 'g',
            Self::Blue => 'b',
            Self::White => 'w',
        }
    }
}
