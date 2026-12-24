use serde::{Deserialize, Serialize};

use super::AxisCalibration;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AxisMapping {
    pub index: u8,
    pub name: String,
    pub mqtt_topic: String,
    pub output_min: f64,
    pub output_max: f64,
    /// 0 = continuous
    pub steps: u32,
    pub curve: String,
    /// Kept for backward compatibility — calibration handles direction now.
    #[serde(default)]
    pub inverted: bool,
    #[serde(default)]
    pub step_labels: Vec<String>,
    /// Value of each label when they are not simply counted up from `output_min`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub step_values: Vec<f64>,
    /// Drive lever: what it gives at its neutral notch, the number of the label or the value. The
    /// halves of the travel lead from there to both ends, and everything above it is power.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neutral: Option<f64>,
    /// Cruise control: the value at its neutral notch (0 km/h). Below that notch the lever is off and
    /// sends `output_min`, above it the value runs from here to `output_max`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off_below: Option<f64>,
    /// Display component type: "kombihebel", "stepped", or "linear".
    #[serde(default = "default_display_type")]
    pub display_type: String,
    /// Physical manipulator type: "universal", "kombihebel", or "stepped".
    /// Drives calibration flow, normalization, and preset suggestions.
    #[serde(default = "default_manipulator_type")]
    pub manipulator_type: String,
    /// Per-axis calibration (raw ADC top/bottom/center).
    #[serde(default)]
    pub calibration: AxisCalibration,
}

fn default_display_type() -> String {
    "linear".to_string()
}

fn default_manipulator_type() -> String {
    "universal".to_string()
}

const CENTER: f64 = 8192.0;

impl AxisMapping {
    fn is_labelled(&self) -> bool {
        self.step_labels.len() > 1
    }

    /// The neutral notch of a drive lever, a label number or a value. Without `neutral` in the profile
    /// zero counts, but not for labels: on Elf and Traxx they mean "increase" or "hold".
    fn notch(&self) -> Option<f64> {
        let field = self.mqtt_topic.rsplit('/').next();
        let drives = matches!(field, Some("drive_handle" | "main_controller"));
        self.neutral
            .or_else(|| (drives && self.step_labels.is_empty()).then_some(0.0))
    }

    /// What to send to take the power away. None for a lever that gives no power.
    pub fn power_off(&self) -> Option<f64> {
        if self.off_below.is_some() {
            return Some(self.output_min);
        }
        let notch = self.notch()?;
        Some(if self.is_labelled() {
            self.step_value(notch as usize)
        } else {
            notch
        })
    }

    /// Whether a sent value asks for power, or holds the power there is.
    pub fn has_power(&self, sent: f32) -> bool {
        if self.off_below.is_some() {
            return f64::from(sent) > self.output_min;
        }
        let Some(notch) = self.notch() else {
            return false;
        };
        if !self.is_labelled() {
            return f64::from(sent) > notch;
        }
        let step = (0..self.step_labels.len()).find(|i| self.step_value(*i) as f32 == sent);
        step.is_some_and(|i| i as f64 > notch)
    }

    fn step_value(&self, step: usize) -> f64 {
        // A switch may have more positions than the vehicle has values: the rest repeat the last.
        let counted = || (self.output_min + step as f64).min(self.output_max);
        self.step_values.get(step).copied().unwrap_or_else(counted)
    }

    /// Place between two ends for a 0..1 position, by way of the neutral notch in the middle.
    fn travel(&self, normalized: f64, from: f64, to: f64) -> f64 {
        match self.neutral {
            Some(notch) if normalized < 0.5 => from + normalized * 2.0 * (notch - from),
            Some(notch) => notch + (normalized - 0.5) * 2.0 * (to - notch),
            None => from + normalized * (to - from),
        }
    }

    /// A continuous axis for a 0..1 position: `travel`, or off below the neutral notch.
    fn level(&self, normalized: f64) -> f64 {
        match self.off_below {
            // The firmware reports 8192 for a lever it holds at neutral (no sensor, not calibrated).
            Some(_) if normalized <= CENTER / 16383.0 => self.output_min,
            Some(zero) => zero + (normalized - 0.5) * 2.0 * (self.output_max - zero),
            None => self.travel(normalized, self.output_min, self.output_max),
        }
    }

    /// The 0..1 position in the middle of a step, for a lever with stored stops.
    pub fn place_of(&self, step: usize) -> f64 {
        let (at, last) = (step as f64, (self.step_labels.len().max(2) - 1) as f64);
        match self.neutral {
            Some(notch) if at < notch => at / notch / 2.0,
            Some(notch) if at > notch => 0.5 + (at - notch) / (last - notch) / 2.0,
            Some(_) => 0.5,
            None => at / last,
        }
    }

    fn step(&self, normalized: f64) -> usize {
        let last = self.step_labels.len() - 1;
        let step = self.travel(normalized, 0.0, last as f64).round();
        (step as usize).min(last)
    }

    /// Simulator value for a 0..1 position: one value per label, whole steps for notched
    /// levers, otherwise three decimals, finer than one step of the lever sensor.
    pub fn output_value(&self, normalized: f64) -> f64 {
        if self.is_labelled() {
            return self.step_value(self.step(normalized));
        }
        let val = self.level(normalized);
        if self.steps > 0 {
            val.round()
        } else {
            (val * 1000.0).round() / 1000.0
        }
    }

    pub fn compute_display_output(&self, normalized: f64) -> String {
        if !self.step_labels.is_empty() {
            return self.step_labels[self.step(normalized)].clone();
        }
        let val = self.level(normalized);
        if self.steps > 0 {
            format!("{}", val.round() as i64)
        } else {
            format!("{:.1}", val)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::controller_profile::{ControllerProfile, tests::BUNDLED};

    /// `output_value` as it was before `off_below`: every shipped axis must still give the same.
    fn before(a: &AxisMapping, n: f64) -> f64 {
        let travel = |from: f64, to: f64| match a.neutral {
            Some(m) if n < 0.5 => from + n * 2.0 * (m - from),
            Some(m) => m + (n - 0.5) * 2.0 * (to - m),
            None => from + n * (to - from),
        };
        if a.step_labels.len() > 1 {
            let last = a.step_labels.len() - 1;
            let step = (travel(0.0, last as f64).round() as usize).min(last);
            return a
                .step_values
                .get(step)
                .copied()
                .unwrap_or_else(|| (a.output_min + step as f64).min(a.output_max));
        }
        let v = travel(a.output_min, a.output_max);
        if a.steps > 0 {
            v.round()
        } else {
            (v * 1000.0).round() / 1000.0
        }
    }

    #[test]
    fn shipped_axes_give_what_they_gave_before_over_the_whole_travel() {
        for json in BUNDLED {
            let profile: ControllerProfile = serde_json::from_str(json).unwrap();
            for axis in profile.axes.iter().filter(|a| a.off_below.is_none()) {
                for raw in 0..=16383 {
                    let n = f64::from(raw) / 16383.0;
                    assert_eq!(
                        axis.output_value(n),
                        before(axis, n),
                        "{} {}",
                        profile.name,
                        axis.name
                    );
                }
            }
        }
    }

    #[test]
    fn cruise_control_is_off_below_its_neutral_notch() {
        let json = BUNDLED.iter().find(|j| j.contains("offBelow")).unwrap();
        let profile: ControllerProfile = serde_json::from_str(json).unwrap();
        let a = profile.axes.iter().find(|a| a.off_below.is_some()).unwrap();
        assert_eq!(a.output_value(0.0), -1.0);
        assert_eq!(a.output_value(0.4999), -1.0);
        // 8192 is what the firmware says for a lever it holds at neutral: that is OFF, never 0.007.
        assert_eq!(a.output_value(8192.0 / 16383.0), -1.0);
        assert!(a.output_value(8193.0 / 16383.0) > 0.0);
        assert_eq!(a.output_value(1.0), 120.0);
        // Like the drive lever: nothing is sent before the lever was at OFF once, and a lost link sends OFF.
        assert_eq!(a.power_off(), Some(-1.0));
        assert!(!a.has_power(-1.0) && a.has_power(0.0) && a.has_power(120.0));
    }

    /// Used by `prototypes/missing-levers/chain.py`: runs the real `output_value` for an axis and the
    /// 14-bit positions of a file, `CHAIN_IN` = `{"axis": {...}, "positions": [...]}`, answer in `CHAIN_OUT`.
    #[test]
    #[ignore = "driven by chain.py"]
    fn values_for_chain_py() {
        let (Ok(from), Ok(to)) = (std::env::var("CHAIN_IN"), std::env::var("CHAIN_OUT")) else {
            return;
        };
        let input: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(from).unwrap()).unwrap();
        let axis: AxisMapping = serde_json::from_value(input["axis"].clone()).unwrap();
        let values: Vec<f64> = input["positions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| axis.output_value(p.as_f64().unwrap() / 16383.0))
            .collect();
        std::fs::write(to, serde_json::to_string(&values).unwrap()).unwrap();
    }
}
