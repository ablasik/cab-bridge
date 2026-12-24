use serde::{Deserialize, Serialize};

/// A preset configuration for a specific manipulator type + use case.
///
/// Used in the editor to auto-populate axis fields when the user picks
/// a manipulator type and variant.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManipulatorPreset {
    pub manipulator_type: String,
    pub label: String,
    pub name: String,
    pub display_type: String,
    pub output_min: f64,
    pub output_max: f64,
    pub steps: u32,
    pub step_labels: Vec<String>,
    pub default_deadzone: f64,
}

pub fn all_presets() -> Vec<ManipulatorPreset> {
    vec![
        ManipulatorPreset {
            manipulator_type: "universal".into(),
            label: "Throttle EU07 (0\u{2013}43)".into(),
            name: "Throttle".into(),
            display_type: "linear".into(),
            output_min: 0.0,
            output_max: 43.0,
            steps: 43,
            step_labels: vec![],
            default_deadzone: 0.0,
        },
        ManipulatorPreset {
            manipulator_type: "universal".into(),
            label: "Shunt Regulator (0\u{2013}6)".into(),
            name: "Shunt Regulator".into(),
            display_type: "linear".into(),
            output_min: 0.0,
            output_max: 6.0,
            steps: 6,
            step_labels: vec![],
            default_deadzone: 0.0,
        },
        ManipulatorPreset {
            manipulator_type: "universal".into(),
            label: "AFB (0.0\u{2013}1.0)".into(),
            name: "AFB".into(),
            display_type: "linear".into(),
            output_min: 0.0,
            output_max: 1.0,
            steps: 0,
            step_labels: vec![],
            default_deadzone: 0.02,
        },
        ManipulatorPreset {
            manipulator_type: "kombihebel".into(),
            label: "Drive/Brake (\u{2212}1 to 1)".into(),
            name: "Drive/Brake".into(),
            display_type: "kombihebel".into(),
            output_min: -1.0,
            output_max: 1.0,
            steps: 0,
            step_labels: vec![],
            default_deadzone: 0.04,
        },
        ManipulatorPreset {
            manipulator_type: "stepped".into(),
            label: "Train Brake EU07 (9 pos)".into(),
            name: "Train Brake".into(),
            display_type: "stepped".into(),
            output_min: 0.0,
            output_max: 8.0,
            steps: 9,
            step_labels: vec![
                "Off".into(),
                "Fill".into(),
                "Drive".into(),
                "Initial".into(),
                "Stage 1".into(),
                "Stage 2".into(),
                "Full Svc".into(),
                "Re-apply".into(),
                "Emergency".into(),
            ],
            default_deadzone: 0.0,
        },
        ManipulatorPreset {
            manipulator_type: "stepped".into(),
            label: "Brake Valve generic (12 pos)".into(),
            name: "Brake Valve".into(),
            display_type: "stepped".into(),
            output_min: 0.0,
            output_max: 11.0,
            steps: 12,
            step_labels: vec![
                "Release".into(),
                "Running".into(),
                "Lap".into(),
                "Apply 1".into(),
                "Apply 2".into(),
                "Apply 3".into(),
                "Apply 4".into(),
                "Apply 5".into(),
                "Apply 6".into(),
                "Apply 7".into(),
                "Full Svc".into(),
                "Emergency".into(),
            ],
            default_deadzone: 0.0,
        },
    ]
}
