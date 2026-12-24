use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedMapping {
    pub index: u8,
    pub name: String,
    pub mqtt_topic: String,
    #[serde(default = "default_threshold")]
    pub threshold: f64,
    #[serde(default = "default_color")]
    pub color: String,
    /// Index of the button with this lamp in it, on hardware with lit buttons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<u8>,
}

fn default_threshold() -> f64 {
    0.5
}

fn default_color() -> String {
    "white".to_string()
}
