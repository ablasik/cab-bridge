use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::{ControlRole, to_game};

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
        let choice = self.control_type == ControlType::Choice;
        let Some(topic) = self.highest.as_ref().filter(|_| choice) else {
            return self.options.len();
        };
        let high = values.get(topic).map(|high| to_game(*high));
        // As the game has them: 0.9 of the profile is a little more than 0.9 of the game.
        let within = |o: &&ScreenOption| high.is_some_and(|high| to_game(o.value) <= high);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_choice_ends_at_the_highest_value() {
        let control = |kind: &str| -> ScreenControl {
            let options =
                [0.0, 0.7, 0.9, 1.0].map(|v| serde_json::json!({"label": "", "value": v}));
            serde_json::from_value(serde_json::json!({"label": "Brake", "type": kind,
                "mqttTopic": "a/brake", "highest": "a/high", "options": options}))
            .unwrap()
        };
        let told = |high: f32| HashMap::from([("a/high".to_owned(), f64::from(high))]);
        for (high, offered) in [(-1.0, 1), (0.0, 1), (0.7, 2), (0.9, 3), (1.0, 4)] {
            assert_eq!(control("choice").offered(&told(high)), offered, "{high}");
        }
        assert_eq!(control("choice").offered(&HashMap::new()), 1);
        assert_eq!(control("toggle").offered(&told(0.0)), 4);
    }
}
