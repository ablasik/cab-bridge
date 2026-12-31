use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::ControlRole;

/// A vehicle function operated from the controller's screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenControl {
    pub label: String,
    #[serde(rename = "type")]
    pub control_type: ControlType,
    pub mqtt_topic: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<ControlRole>,
    pub options: Vec<ScreenOption>,
    /// Topic on which the game tells the highest value that the vehicle has. The options of a choice end there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highest: Option<String>,
    /// Ask before sending, for decoupling or switching off a safety system.
    #[serde(default)]
    pub confirm: bool,
    /// Kept in the profile, but not shown on the screen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

impl ScreenControl {
    pub fn role(&self) -> Option<ControlRole> {
        self.role.or_else(|| ControlRole::named(&self.mqtt_topic))
    }

    /// How many of the options the vehicle in the game has. Only the first one until the game told it.
    pub fn offered(&self, values: &HashMap<String, f64>) -> usize {
        let Some(topic) = &self.highest else {
            return self.options.len();
        };
        let within = |o: &&ScreenOption| values.get(topic).is_some_and(|high| o.value <= *high);
        let count = self.options.iter().take_while(within).count();
        count.max(1).min(self.options.len())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ControlType {
    /// A press switches between two options.
    Toggle,
    /// A press sends the second option and then the first.
    Momentary,
    /// The knob picks one of the options.
    Choice,
}

impl std::fmt::Display for ControlType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Toggle => "toggle",
            Self::Momentary => "momentary",
            Self::Choice => "choice",
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenOption {
    pub label: String,
    pub value: f64,
}
