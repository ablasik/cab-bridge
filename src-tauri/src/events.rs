use serde::{Deserialize, Serialize};

use crate::models::{ControllerProfile, ControllerState, SimulatorState};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerStatePayload {
    pub state: ControllerState,
    /// Raw ADC values before calibration normalization.
    pub raw_axes: Vec<i32>,
    /// Power stays off after a lost link until the drive lever passes through zero.
    pub drive_held: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulatorStatePayload {
    pub state: SimulatorState,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialRawPayload {
    pub direction: String,
    pub message: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialConnectionPayload {
    pub connected: bool,
    pub port: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttConnectionPayload {
    pub connected: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileChangedPayload {
    pub profile: ControllerProfile,
}
