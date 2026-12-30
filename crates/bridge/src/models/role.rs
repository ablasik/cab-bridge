//! What a control is for the safety rules, whatever the game calls its topic. A profile says it with `role`. Without one the
//! names of SimRail count, so the profiles that players made before keep their protection. No other place knows these names.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AxisRole {
    /// Gives power above its zero.
    Drive,
}

/// Of a button, or of a function on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlRole {
    /// Always goes out, and stays after a lost link.
    EmergencyBrake,
    /// Another cab does not know the levers: no power before they were at zero.
    Cab,
    /// A cruise control can give power by itself. Its lowest value is off.
    Cruise,
    /// The game does not report them, so the lamp of a button that switches them shows the last command.
    Pantographs,
}

/// The warnings that the buzzer of the desk sounds for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LampRole {
    Shp,
    Alerter,
}

fn field(topic: &str) -> &str {
    topic.rsplit('/').next().unwrap_or_default()
}

impl AxisRole {
    pub(super) fn named(topic: &str) -> Option<Self> {
        matches!(field(topic), "drive_handle" | "main_controller").then_some(Self::Drive)
    }
}

impl ControlRole {
    pub(super) fn named(topic: &str) -> Option<Self> {
        match field(topic) {
            "active_cab" | "active_cabin_rq" | "cabin_activation" | "activation_handle" => {
                Some(Self::Cab)
            }
            // On the older panel the brake has no lever, only the button.
            "main_brake" => Some(Self::EmergencyBrake),
            "speed_ctrl" => Some(Self::Cruise),
            name if name.contains("emergency_brake") => Some(Self::EmergencyBrake),
            name if name.starts_with("pantograph") => Some(Self::Pantographs),
            _ => None,
        }
    }
}

impl LampRole {
    /// Every vehicle has its own name for the alerter.
    pub(super) fn named(topic: &str) -> Option<Self> {
        let name = field(topic);
        if name.contains("shp") {
            return Some(Self::Shp);
        }
        let mut names = ["alerter", "ca_lamp", "sifa"].iter();
        names.any(|n| name.contains(n)).then_some(Self::Alerter)
    }
}
