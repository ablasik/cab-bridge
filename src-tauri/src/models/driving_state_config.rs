use serde::{Deserialize, Serialize};

use super::EnergyFlowNode;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DrivingStateConfig {
    pub pipe_pressure_threshold: f64,
    pub cylinder_pressure_threshold: f64,
    pub ed_motor_current_threshold: f64,
    pub ed_speed_threshold: f64,
    pub emergency_brake_norm: f64,
    pub traction_throttle_norm: f64,
    pub traction_motor_threshold: f64,
    pub energy_flow: Vec<EnergyFlowNode>,
}

impl Default for DrivingStateConfig {
    fn default() -> Self {
        Self {
            pipe_pressure_threshold: 4.7,
            cylinder_pressure_threshold: 0.3,
            ed_motor_current_threshold: 50.0,
            ed_speed_threshold: 15.0,
            emergency_brake_norm: 0.95,
            traction_throttle_norm: 0.05,
            traction_motor_threshold: 40.0,
            energy_flow: Vec::new(),
        }
    }
}
