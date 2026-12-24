use serde::{Deserialize, Serialize};

/// A vehicle function operated from the controller's screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenControl {
    pub label: String,
    /// "toggle": a press switches between two options. "momentary": a press sends the second
    /// option and then the first. "choice": pick one of the options with the knob.
    #[serde(rename = "type")]
    pub control_type: String,
    pub mqtt_topic: String,
    pub options: Vec<ScreenOption>,
    /// Ask before sending, for decoupling or switching off a safety system.
    #[serde(default)]
    pub confirm: bool,
    /// Kept in the profile, but not shown on the screen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenOption {
    pub label: String,
    pub value: f64,
}
