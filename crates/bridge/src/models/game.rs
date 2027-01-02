use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The game of every profile that does not name one.
pub const SIMRAIL: &str = "simrail";

/// A train simulator with an MQTT broker on this computer: a file in `profiles/games`. What its controls are stands in the
/// profiles of its vehicles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    /// Profiles name it with `game`.
    pub id: String,
    pub name: String,
    pub port: u16,
    /// The topic whose value changes with every other cab or vehicle. Empty when the game does not tell: then only the commands
    /// of a control with the role `cab` count.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cab_topic: String,
    /// It takes a value only with the byte of its type before it, as it sends its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub typed_values: bool,
    /// What the driver has to know, by language.
    #[serde(default)]
    pub texts: BTreeMap<String, GameTexts>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameTexts {
    /// How to start it so that the app can connect.
    pub start: String,
    /// The option of the game that the connection needs.
    pub option: String,
    /// On the screen of the desk while the game does not run: what it waits for, up to 32 characters.
    pub waiting: String,
    /// Under it: how the game connects, up to 32 characters.
    pub help: String,
}

impl Default for Game {
    /// Without its file, as in a damaged installation, SimRail still works.
    fn default() -> Self {
        Self {
            id: SIMRAIL.into(),
            name: "SimRail".into(),
            port: 1883,
            cab_topic: String::new(),
            typed_values: false,
            texts: BTreeMap::new(),
        }
    }
}

impl Game {
    /// The texts in this language, or in English.
    pub fn texts(&self, language: &str) -> Option<&GameTexts> {
        self.texts.get(language).or_else(|| self.texts.get("en"))
    }

    /// Why the app cannot use it.
    pub fn fault(&self) -> Option<&'static str> {
        if self.id.is_empty() || self.name.is_empty() {
            Some("it needs an id and a name")
        } else if self.port == 0 {
            Some("it needs a port")
        } else if self.cab_topic.contains(['+', '#']) {
            Some("its cabTopic must not contain + or #")
        } else {
            None
        }
    }
}
