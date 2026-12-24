use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// State received from simulator via MQTT.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulatorState {
    pub gauges: HashMap<String, f64>,
    pub lamps: HashMap<String, bool>,
    pub timestamp: i64,
}
