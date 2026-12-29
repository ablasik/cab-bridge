use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GaugeZone {
    pub hi: f64,
    /// "normal" | "warning" | "critical"
    #[serde(default = "default_severity")]
    pub severity: String,
}

fn default_severity() -> String {
    "normal".to_string()
}
