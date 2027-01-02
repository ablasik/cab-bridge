use serde::{Deserialize, Serialize};

use super::ControlRole;

/// What only some buttons need.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ButtonExtra {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<ControlRole>,
    /// More topics that get the same values.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// "Switch": what the game reports about this function, above 0.5 is on.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state_topic: String,
    /// "Switch": the topic that gets `value_off`, when it is another one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub off_topic: String,
    /// "Switch": value sent when the button is let go.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rest: Option<f64>,
}

/// `Momentary` and the switches send one value while pressed and another while not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ButtonType {
    #[serde(alias = "momentary")]
    Momentary,
    #[serde(alias = "toggle")]
    Toggle,
    #[serde(alias = "threepositionup")]
    ThreePositionUp,
    #[serde(alias = "threepositiondown")]
    ThreePositionDown,
    /// Sends only when it is pressed.
    #[serde(alias = "set")]
    Set,
    /// Turns a function on and off by turns.
    #[serde(alias = "switch")]
    Switch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ButtonMapping {
    pub index: u8,
    pub name: String,
    #[serde(rename = "type")]
    pub button_type: ButtonType,
    pub mqtt_topic: String,
    pub value_off: f64,
    pub value_on: f64,
    #[serde(flatten)]
    pub extra: ButtonExtra,
}

/// A function of the vehicle that no button is assigned to yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ButtonFunction {
    pub name: String,
    #[serde(rename = "type")]
    pub button_type: ButtonType,
    pub mqtt_topic: String,
    pub value_off: f64,
    pub value_on: f64,
    #[serde(flatten)]
    pub extra: ButtonExtra,
}

impl ButtonMapping {
    /// Acts when it is pressed, not for as long as it is held.
    pub fn acts_once(&self) -> bool {
        matches!(self.button_type, ButtonType::Set | ButtonType::Switch)
    }

    pub fn topics(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.mqtt_topic).chain(&self.extra.also)
    }

    /// What the button is on one of its topics.
    pub fn role_on(&self, topic: &str) -> Option<ControlRole> {
        self.extra.role.or_else(|| ControlRole::named(topic))
    }
}
