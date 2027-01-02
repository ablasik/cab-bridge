use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::{AXIS_CENTER, AXIS_MAX, AxisRole, KNOB_AXIS, place_on_axis};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AxisMapping {
    pub index: u8,
    pub name: String,
    pub mqtt_topic: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<AxisRole>,
    pub output_min: f64,
    pub output_max: f64,
    /// How many positions or parts the range has. 0 = continuous
    pub steps: u32,
    /// The lever turns the other way. Stored stops belong to their labels already, so they do not need it.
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
    /// Train brake without names for its steps: the value of full service. The first quarter of the travel is running, at four
    /// fifths the lever reaches full service, and the last tenth gives `output_max`, the emergency brake.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_end: Option<f64>,
    /// What the game tells about this lever.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported: Option<ReportedLever>,
    /// Takes the place of `output_min`, where that is the emergency brake of the vehicle in the game.
    #[serde(skip)]
    pub full_service: Option<f64>,
    /// Takes the place of `output_min` and `service_end`, as long as the game tells the positions of the valve.
    #[serde(skip)]
    pub valve_service: Option<Service>,
    /// The editor offers the presets of this type.
    #[serde(default)]
    pub manipulator_type: ManipulatorType,
}

/// Topics on which the game tells about a lever, so that one profile fits many vehicles. Until each of them has a value the
/// vehicle in the game does not have this lever, and it gives no power.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReportedLever {
    /// Any value will do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub present: Option<String>,
    /// Takes the place of `outputMax`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_max: Option<String>,
    /// Takes the place of `neutral`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neutral: Option<String>,
    /// The end of the lever that is the emergency brake.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emergency: Option<EmergencyEnd>,
    /// The positions of a brake valve. They take the place of `outputMin` and `serviceEnd`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valve: Option<BrakeValve>,
}

/// Positions of the brake valve of the vehicle, on the scale from `low` to `high` that the lever sends as 0 to 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrakeValve {
    pub low: String,
    pub high: String,
    pub running: String,
    pub full: String,
}

impl BrakeValve {
    fn topics(&self) -> [&String; 4] {
        [&self.low, &self.high, &self.running, &self.full]
    }

    /// The values of running and of full service. None until the game told all of it.
    fn service(&self, values: &HashMap<String, f64>) -> Option<Service> {
        let [low, high, running, full] = self.topics().map(|t| values.get(t).copied());
        let (low, high) = (low?, high?);
        let part = |position: f64| (position - low) / (high - low);
        let service = Service {
            running: part(running?),
            full: part(full?),
        };
        let in_order = high > low && service.running < service.full && service.full < 1.0;
        in_order.then_some(service)
    }
}

/// Values of a train brake without names for its steps.
#[derive(Debug, Clone, Copy)]
pub struct Service {
    pub running: f64,
    pub full: f64,
}

/// Positions of a lever whose last one brakes in emergency in some vehicles. There the lever stops one position before it, and
/// the emergency brake is left to its own control.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmergencyEnd {
    /// Has a value only in a vehicle with such an end. `MaSzyna` tells it before the range: it sends in the order of the names.
    pub position: String,
    pub low: String,
    pub high: String,
}

impl EmergencyEnd {
    /// The part of the travel that one position takes, where the lowest is the emergency brake: of the way down from neutral on a
    /// lever that also drives, whose two sides have a scale of their own, else of the whole way.
    fn one_position(&self, drives_too: bool, values: &HashMap<String, f64>) -> Option<f64> {
        let [position, low, high] =
            [&self.position, &self.low, &self.high].map(|t| values.get(t).copied());
        let (low, high) = (low?, high?);
        let way = if drives_too && low < 0.0 {
            -low
        } else {
            high - low
        };
        (super::same_value(position?, low) && way > 1.0).then_some(1.0 / way)
    }
}

impl ReportedLever {
    pub fn topics(&self) -> impl Iterator<Item = &String> {
        let end = self.emergency.iter().map(|e| &e.position);
        let valve = self.valve.iter().flat_map(BrakeValve::topics);
        self.needed().chain(end).chain(valve)
    }

    /// Those that every vehicle with this lever has.
    fn needed(&self) -> impl Iterator<Item = &String> {
        let range = self.emergency.iter().flat_map(|e| [&e.low, &e.high]);
        [&self.present, &self.output_max, &self.neutral]
            .into_iter()
            .flatten()
            .chain(range)
    }
}

/// What the lever is in the vehicle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ManipulatorType {
    #[default]
    Universal,
    /// Drives and brakes.
    Kombihebel,
    Stepped,
}

impl AxisMapping {
    /// It stops at positions with names.
    pub fn is_labelled(&self) -> bool {
        self.step_labels.len() > 1
    }

    /// The neutral notch of a drive lever, a label number or a value. Without `neutral` in the profile
    /// zero counts, but not for labels: on Elf and Traxx they mean "increase" or "hold".
    fn notch(&self) -> Option<f64> {
        self.neutral
            .or_else(|| (self.drives() && self.step_labels.is_empty()).then_some(0.0))
    }

    pub fn drives(&self) -> bool {
        self.role.or_else(|| AxisRole::named(&self.mqtt_topic)) == Some(AxisRole::Drive)
    }

    /// Whether the vehicle in the game has this lever, as far as the game tells. `values` are those it reported.
    pub fn is_there(&self, values: &HashMap<String, f64>) -> bool {
        let Some(reported) = &self.reported else {
            return true;
        };
        let max = reported.output_max.as_ref().and_then(|t| values.get(t));
        reported.needed().all(|t| values.contains_key(t))
            && max.is_none_or(|m| *m > self.output_min)
    }

    /// Takes the range that the game reported. True when it is another one than before.
    pub fn fit(&mut self, values: &HashMap<String, f64>) -> bool {
        // A brake gives no power, so nothing has to go to zero for it.
        let valve = self.reported.as_ref().and_then(|r| r.valve.as_ref());
        self.valve_service = valve.and_then(|v| v.service(values));
        if !self.is_there(values) {
            return false;
        }
        let Some(reported) = &self.reported else {
            return false;
        };
        let value = |topic: &Option<String>| values.get(topic.as_ref()?).copied();
        let max = value(&reported.output_max).unwrap_or(self.output_max);
        let neutral = value(&reported.neutral).or(self.neutral);
        let one = reported.emergency.as_ref();
        let middle = neutral.filter(|n| *n > self.output_min);
        let one = one.and_then(|e| e.one_position(middle.is_some(), values));
        let top = middle.unwrap_or(max);
        let full_service = one.map(|part| self.output_min + part * (top - self.output_min));
        let same = super::same_value(max, self.output_max)
            && neutral == self.neutral
            && full_service == self.full_service;
        (self.output_max, self.neutral) = (max, neutral);
        self.full_service = full_service;
        !same
    }

    /// Running and full service of a train brake without names for its steps: those of the game, else those of the profile.
    pub fn service(&self) -> Option<Service> {
        let running = self.output_min;
        let of_profile = || self.service_end.map(|full| Service { running, full });
        self.valve_service.or_else(of_profile)
    }

    /// What to send to take the power away. None for a lever that gives no power.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the number of a label"
    )]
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
            return sent > super::to_game(self.output_min);
        }
        let Some(notch) = self.notch() else {
            return false;
        };
        if !self.is_labelled() {
            return sent > super::to_game(notch);
        }
        let step = (0..self.step_labels.len())
            .find(|i| super::same_value(super::to_game(self.step_value(*i)).into(), sent.into()));
        step.is_some_and(|i| i as f64 > notch)
    }

    fn step_value(&self, step: usize) -> f64 {
        // A switch may have more positions than the vehicle has values: the rest repeat the last.
        let counted = || (self.output_min + step as f64).min(self.output_max);
        self.step_values.get(step).copied().unwrap_or_else(counted)
    }

    /// The neutral that lies in the middle of the travel. A knob has none there: its places lie evenly from end to end.
    fn centre(&self) -> Option<f64> {
        self.neutral.filter(|_| self.index != KNOB_AXIS)
    }

    /// Place between two ends for a 0..1 position, by way of the neutral notch in the middle.
    fn travel(&self, normalized: f64, from: f64, to: f64) -> f64 {
        // The neutral of the firmware lies half a step beside the middle: there a wide axis would never give zero.
        if (normalized - 0.5).abs() < 0.6 / f64::from(AXIS_MAX) {
            return self.centre().unwrap_or_else(|| f64::midpoint(from, to));
        }
        match self.centre() {
            Some(notch) if normalized < 0.5 => from + normalized * 2.0 * (notch - from),
            Some(notch) => notch + (normalized - 0.5) * 2.0 * (to - notch),
            None => from + normalized * (to - from),
        }
    }

    /// A continuous axis for a 0..1 position: `travel`, or off below the neutral notch.
    fn level(&self, normalized: f64) -> f64 {
        if let Some(Service { running, full }) = self.service() {
            // The brake lever S10 rests at every fifth: the second position is running, the fifth full service, and halfway to
            // the sixth the emergency brake begins, as with names.
            const RUNNING: f64 = 0.25;
            const FULL: f64 = 0.8;
            const EMERGENCY: f64 = 0.9;
            return if normalized < EMERGENCY {
                let braking = ((normalized - RUNNING) / (FULL - RUNNING)).clamp(0.0, 1.0);
                running + braking * (full - running)
            } else {
                self.output_max
            };
        }
        match self.off_below {
            Some(_) if normalized <= place_on_axis(AXIS_CENTER) => self.output_min,
            Some(zero) => zero + (normalized - 0.5) * 2.0 * (self.output_max - zero),
            None => {
                let from = self.full_service.unwrap_or(self.output_min);
                self.travel(normalized, from, self.output_max)
            }
        }
    }

    /// The 0..1 position in the middle of a step, for a lever with stored stops.
    pub fn place_of(&self, step: usize) -> f64 {
        let (at, last) = (step as f64, (self.step_labels.len().max(2) - 1) as f64);
        match self.centre() {
            Some(notch) if at < notch => at / notch / 2.0,
            Some(notch) if at > notch => 0.5 + (at - notch) / (last - notch) / 2.0,
            Some(_) => 0.5,
            None => at / last,
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the number of a label, 0 when below"
    )]
    pub fn step(&self, normalized: f64) -> usize {
        let last = self.step_labels.len().saturating_sub(1);
        let step = self.travel(normalized, 0.0, last as f64).round();
        (step as usize).min(last)
    }

    /// Simulator value for a 0..1 position: one value per label, whole steps for notched
    /// levers, otherwise three decimals, finer than one step of the lever sensor.
    pub fn output_value(&self, normalized: f64) -> f64 {
        if self.is_labelled() {
            return self.step_value(self.step(normalized));
        }
        self.rounded(self.level(normalized))
    }

    /// The nearest value that the lever gives: whole numbers when the range has room for all positions, otherwise parts of it.
    /// They count from the value without power.
    fn rounded(&self, value: f64) -> f64 {
        if let Some(neutral) = self.neutral.filter(|n| super::same_value(*n, value)) {
            return neutral;
        }
        // Below full service lies the emergency brake, which is no step.
        let from = self.full_service.unwrap_or(self.output_min);
        let (low, high) = (from.min(self.output_max), from.max(self.output_max));
        let positions = high.floor() - low.ceil() + 1.0;
        let steps = f64::from(self.steps);
        // The steps belong to the range of the profile. The game counts positions.
        let told = self
            .reported
            .as_ref()
            .is_some_and(|r| r.output_max.is_some());
        let off = self.power_off();
        // The places of a valve are its steps already.
        let mut near = if self.steps == 0 || low >= high || self.service().is_some() {
            value
        } else if steps <= positions || told {
            value.round().max(low).min(high)
        } else {
            let zero = off.unwrap_or(from);
            let size = (high - low) / steps;
            let step = zero + ((value - zero) / size).round() * size;
            step.max(low).min(high)
        };
        // An end beside the steps is a position too.
        for end in [low, high] {
            if (value - end).abs() < (value - near).abs() {
                near = end;
            }
        }
        let near = (near * 1000.0).round() / 1000.0;
        // Rounded past the value without power it would be power, or braking.
        match off {
            Some(off) if value <= off => near.min(off),
            Some(off) => near.max(off),
            None => near,
        }
    }

    pub fn compute_display_output(&self, normalized: f64) -> String {
        if self.is_labelled()
            && let Some(label) = self.step_labels.get(self.step(normalized))
        {
            return label.clone();
        }
        let value = self.level(normalized);
        if self.steps > 0 {
            // Without the sign of a negative zero.
            (self.rounded(value) + 0.0).to_string()
        } else {
            format!("{value:.1}")
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::models::controller_profile::{ControllerProfile, tests::BUNDLED};
    use crate::models::to_game;

    /// One lever of each kind, at the ends, the quarters and the middle of its travel.
    #[test]
    fn a_lever_gives_the_values_of_its_profile() {
        let cases = [
            // Straight from one end to the other.
            ("impuls2-desk", 0, [-1.0, -0.5, 0.0, 0.5, 1.0]),
            // Neutral in the middle: only the upper half gives power, in whole steps or not.
            ("eu07-desk", 0, [0.0, 0.0, 0.0, 22.0, 43.0]),
            ("ed250-desk", 0, [0.0, 0.0, 0.0, 0.5, 1.0]),
            // Positions with names, counted from outputMin, with the neutral one in the middle.
            ("traxx-e186-desk", 0, [0.0, 2.0, 3.0, 5.0, 7.0]),
            ("elf-desk", 0, [1.0, 2.0, 3.0, 4.0, 5.0]),
            // Positions with values of their own.
            ("cd163-desk", 0, [4.0, 4.0, 4.0, 2.0, 0.0]),
            ("en57-desk", 1, [0.0, 2.0, 4.0, 5.0, 6.0]),
        ];
        let all = BUNDLED.map(|json| serde_json::from_str::<ControllerProfile>(json).unwrap());
        for (name, axis, expected) in cases {
            let profile = all.iter().find(|p| p.name == name).unwrap();
            let values = [0.0, 0.25, 0.5, 0.75, 1.0].map(|n| profile.axes[axis].output_value(n));
            assert_eq!(values, expected, "{name}");
        }
    }

    /// Both ways round, and only there.
    #[test]
    fn neutral_of_a_wide_axis_is_exactly_zero() {
        let mut profile: ControllerProfile = serde_json::from_str(BUNDLED[0]).unwrap();
        let a = &mut profile.axes[0];
        (a.output_min, a.output_max, a.steps) = (-100.0, 100.0, 0);
        (a.neutral, a.off_below) = (None, None);
        a.step_labels.clear();
        a.step_values.clear();
        let at = |raw: i32| a.output_value(f64::from(raw) / 16383.0);
        assert_eq!([8191, 8192].map(at), [0.0, 0.0]);
        assert!(at(8190) < 0.0 && at(8193) > 0.0);
        // The same with a neutral of its own, where the lower half gives nothing.
        (a.output_min, a.output_max, a.neutral) = (0.0, 43.0, Some(0.0));
        let at = |raw: i32| a.output_value(f64::from(raw) / 16383.0);
        assert_eq!([0, 8191, 8192].map(at), [0.0; 3]);
        assert!(at(8193) > 0.0);
    }

    /// A combined lever from full braking to full power does not jump between its ends.
    #[test]
    fn the_steps_of_a_small_range_are_parts_of_it() {
        let mut profile: ControllerProfile = serde_json::from_str(BUNDLED[0]).unwrap();
        let a = &mut profile.axes[0];
        a.mqtt_topic = "physics_input_general/drive_handle".into();
        (a.role, a.neutral, a.off_below) = (None, None, None);
        a.step_labels.clear();
        a.step_values.clear();
        let places = [0.0, 0.3, 0.5, 0.54, 0.7, 1.0];
        for (min, max, steps, expected) in [
            (-1.0, 1.0, 10, [-1.0, -0.4, 0.0, 0.0, 0.4, 1.0]),
            // No step lies on neutral when they count from the end.
            (-1.0, 1.0, 5, [-1.0, -0.4, 0.0, 0.0, 0.4, 1.0]),
            (-1.0, 1.0, 2, [-1.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
            // As many steps as positions, the ends count too.
            (-1.0, 1.0, 3, [-1.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
            (0.0, 8.0, 9, [0.0, 2.0, 4.0, 4.0, 6.0, 8.0]),
            // Only one whole number lies in it, and no lever leaves its range.
            (-0.5, 0.5, 2, [-0.5, 0.0, 0.0, 0.0, 0.0, 0.5]),
            (0.0, 5.6, 6, [0.0, 2.0, 3.0, 3.0, 4.0, 5.6]),
            (0.0, 0.5, 1, [0.0, 0.0, 0.0, 0.5, 0.5, 0.5]),
            (0.0, 43.0, 43, [0.0, 13.0, 22.0, 23.0, 30.0, 43.0]),
            (0.0, 43.0, 10, [0.0, 13.0, 22.0, 23.0, 30.0, 43.0]),
            (1.0, 1.0, 4, [1.0; 6]),
        ] {
            (a.output_min, a.output_max, a.steps) = (min, max, steps);
            assert_eq!(places.map(|n| a.output_value(n)), expected, "{steps}");
        }
        (a.output_min, a.output_max, a.steps) = (-1.0, 1.0, 10);
        assert_eq!(a.compute_display_output(0.7), "0.4");
        (a.output_min, a.steps) = (0.0, 4);
        assert_eq!(a.compute_display_output(0.25), "0.25");
    }

    /// Full braking and full service lie close to the emergency brake.
    #[test]
    fn steps_do_not_round_a_lever_into_the_emergency_brake() {
        let json = include_str!("../../../../profiles/maszyna-unit-desk.json");
        let mut profile: ControllerProfile = serde_json::from_str(json).unwrap();
        for steps in [0, 1, 2, 3, 10, 20] {
            let drive = &mut profile.axes[0];
            (drive.output_min, drive.output_max, drive.steps) = (0.0, 1.0, steps);
            (drive.neutral, drive.full_service) = (Some(0.5), Some(0.05));
            for raw in (0..=16_383).step_by(13) {
                let sent = drive.output_value(f64::from(raw) / 16383.0);
                assert!(sent >= 0.05, "{sent} at {raw}, {steps} steps");
            }
            assert_eq!(drive.output_value(0.0), 0.05);
            let brake = &mut profile.axes[1];
            (brake.output_min, brake.output_max, brake.steps) = (0.0, 1.0, steps);
            brake.service_end = Some(0.909);
            assert_eq!(
                [0.2, 0.8, 0.89].map(|n| brake.output_value(n)),
                [0.0, 0.909, 0.909]
            );
            assert_eq!(brake.output_value(0.9), 1.0);
        }
    }

    /// Whatever a player enters: no power up to neutral, no way back, and both ends can be reached.
    #[test]
    fn a_drive_lever_of_any_range_is_safe_over_its_whole_travel() {
        let mut profile: ControllerProfile = serde_json::from_str(BUNDLED[0]).unwrap();
        let a = &mut profile.axes[0];
        a.off_below = None;
        a.step_labels.clear();
        a.step_values.clear();
        let ends = [
            -1.0, -0.7, -0.5, -0.1, 0.0, 0.1, 0.4, 0.5, 1.0, 5.4, 5.6, 8.0,
        ];
        for (min, max) in ends.iter().flat_map(|a| ends.map(|b| (*a, b))) {
            for steps in [0, 1, 2, 3, 5, 9, 10, 100] {
                for part in [0.0, 0.1, 0.37, 0.5, 1.0] {
                    // As somebody writes it.
                    let neutral: f64 = min + part * (max - min);
                    let neutral = (neutral * 1e6).round() / 1e6;
                    (a.output_min, a.output_max) = (min, max);
                    (a.steps, a.neutral) = (steps, Some(neutral));
                    let case = format!("{min} to {max}, {steps} steps, neutral {neutral}");
                    let sent = |raw: i32| a.output_value(f64::from(raw) / 16383.0);
                    let all: Vec<f64> = (0..=16_383).step_by(13).map(sent).collect();
                    let up = all.is_sorted();
                    assert!(up || all.iter().rev().is_sorted(), "{case}");
                    assert_eq!([sent(8191), sent(8192)], [neutral; 2], "{case}");
                    assert_eq!([0, 16_383].map(sent).map(to_game), [min, max].map(to_game));
                    if min < max {
                        let power = all.iter().take(630).any(|v| a.has_power(to_game(*v)));
                        assert!(up && !power, "{case}");
                    }
                }
            }
        }
    }

    /// The game has less precision than the profile, and a whole number would be more than such a neutral.
    #[test]
    fn a_neutral_that_is_no_round_number_gives_no_power() {
        let mut profile: ControllerProfile = serde_json::from_str(BUNDLED[0]).unwrap();
        let a = &mut profile.axes[0];
        a.off_below = None;
        a.step_labels.clear();
        a.step_values.clear();
        for neutral in [0.1, 0.3, 0.6667, 2.4, 2.5, 2.6] {
            for steps in [0, 10, 100] {
                (a.output_max, a.steps, a.neutral) = (10.0, steps, Some(neutral));
                for min in [0.0, neutral] {
                    a.output_min = min;
                    let sent = |raw: i32| to_game(a.output_value(f64::from(raw) / 16383.0));
                    let power = |raw| a.has_power(sent(raw));
                    assert!(!(0..=8192).any(power), "{neutral} {steps}");
                    assert!(power(12_000), "{neutral} {steps}");
                    assert_eq!(sent(8192), to_game(neutral));
                    // No way towards power leads back to the brakes.
                    assert!((0..=16_383).map(sent).is_sorted(), "{neutral} {steps}");
                }
            }
        }
    }

    /// Profiles that players made before `neutral` was there say nothing about zero.
    #[test]
    fn a_drive_lever_without_a_neutral_notch_is_known_by_its_name() {
        let mut profile: ControllerProfile = serde_json::from_str(BUNDLED[0]).unwrap();
        let a = &mut profile.axes[0];
        (a.role, a.neutral, a.off_below) = (None, None, None);
        a.step_labels.clear();
        for (field, off) in [
            ("drive_handle", Some(0.0)),
            ("main_controller", Some(0.0)),
            ("main_brake", None),
        ] {
            a.mqtt_topic = format!("physics_input_general/{field}");
            assert_eq!(a.power_off(), off, "{field}");
            assert_eq!(a.has_power(1.0), off.is_some(), "{field}");
        }
        // With names for its positions zero can mean anything: such a profile has to say it.
        a.mqtt_topic = "physics_input_general/drive_handle".into();
        a.step_labels = vec!["-".into(), "+".into()];
        assert_eq!(a.power_off(), None);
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
}
