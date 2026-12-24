use serde::{Deserialize, Serialize};

use super::GaugeZone;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardGauge {
    pub name: String,
    pub mqtt_topic: String,
    pub unit: String,
    #[serde(default)]
    pub min: f64,
    #[serde(default = "default_max")]
    pub max: f64,
    #[serde(default)]
    pub decimals: u8,
    /// 1=hero/speed, 2=primary, 3=secondary
    #[serde(default = "default_tier")]
    pub tier: u8,
    #[serde(default)]
    pub zones: Vec<GaugeZone>,
}

fn default_max() -> f64 {
    100.0
}

fn default_tier() -> u8 {
    2
}
