use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::models::{
    AxisMapping, ButtonMapping, ControlType, ControllerProfile, DashboardGauge, LedMapping,
    MAX_AXES, MAX_BUTTONS, ManipulatorType,
};
use crate::serial::menu::MAX_CONTROLS;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationResult {
    pub is_valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// A desk has room for this many lamps.
const MAX_LEDS: usize = 24;
/// What the screen of the desk shows (src-firmware/firmware/telemetry.h).
const MAX_LABEL: usize = 16;
const MAX_VALUE: usize = 8;

pub fn validate(profile: &ControllerProfile) -> ValidationResult {
    let mut found = ValidationResult::default();
    found.whole(profile);
    found.axes(&profile.axes);
    found.buttons(&profile.buttons);
    found.leds(&profile.leds);
    found.gauges(&profile.gauges);
    found.screen_controls(profile);
    found.topics(profile);
    found.is_valid = found.errors.is_empty();
    found
}

impl ValidationResult {
    fn error(&mut self, text: impl Into<String>) {
        self.errors.push(text.into());
    }

    fn warning(&mut self, text: String) {
        self.warnings.push(text);
    }

    fn whole(&mut self, profile: &ControllerProfile) {
        if profile.name.is_empty() {
            self.error("Profile name is required");
        }
        if profile.locomotive.is_empty() {
            self.error("Locomotive required");
        }
        if profile.axes.is_empty() && profile.buttons.is_empty() {
            self.error("Profile must have at least 1 axis or button");
        }
        for (kind, found, most) in [
            ("axes", profile.axes.len(), MAX_AXES),
            ("buttons", profile.buttons.len(), MAX_BUTTONS),
            ("LEDs", profile.leds.len(), MAX_LEDS),
        ] {
            if found > most {
                self.error(format!("Max {most} {kind} allowed, found {found}"));
            }
        }
    }

    fn axes(&mut self, axes: &[AxisMapping]) {
        let (mut indexes, mut topics) = (HashSet::new(), HashSet::new());
        for axis in axes {
            let (name, index, topic) = (&axis.name, axis.index, &axis.mqtt_topic);
            if !topic.is_empty() && !topics.insert(topic) {
                self.error(format!("Duplicate axis topic: {topic}"));
            }
            if !indexes.insert(index) {
                self.error(format!("Duplicate axis index: {index}"));
            }
            if name.is_empty() {
                self.error(format!("Axis {index} needs a name"));
            }
            if usize::from(index) >= MAX_AXES {
                self.error(format!("Axis '{name}' needs an index below {MAX_AXES}"));
            }
            // A labelled lever counts its positions, another one has a value.
            let (from, to) = if axis.is_labelled() {
                (0.0, axis.step_labels.len() as f64 - 1.0)
            } else {
                (axis.output_min, axis.output_max)
            };
            let travel = from.min(to)..=from.max(to);
            if axis.neutral.is_some_and(|n| !travel.contains(&n)) {
                self.error(format!(
                    "Axis '{name}' has its neutral position outside the travel"
                ));
            }
            if !axis.step_values.is_empty() && axis.step_values.len() != axis.step_labels.len() {
                self.error(format!("Axis '{name}' needs one stepValue for each label"));
            }
            if axis.manipulator_type == ManipulatorType::Stepped && axis.step_labels.is_empty() {
                self.warning(format!("Stepped axis '{name}' has no stepLabels"));
            }
        }
    }

    fn buttons(&mut self, buttons: &[ButtonMapping]) {
        let mut indexes = HashSet::new();
        for button in buttons {
            let (name, index) = (&button.name, button.index);
            if !indexes.insert(index) {
                self.error(format!("Duplicate button index: {index}"));
            }
            if name.is_empty() {
                self.error(format!("Button {index} needs a name"));
            }
            if usize::from(index) >= MAX_BUTTONS {
                self.error(format!(
                    "Button '{name}' needs an index below {MAX_BUTTONS}"
                ));
            }
        }
    }

    fn leds(&mut self, leds: &[LedMapping]) {
        // Lamp state is shared by MQTT topic in the simulator and on the desk.
        let mut thresholds = HashMap::new();
        for led in leds {
            let (name, index, topic) = (&led.name, led.index, &led.mqtt_topic);
            let other = |old: f64| old != led.threshold;
            if !topic.is_empty() && thresholds.insert(topic, led.threshold).is_some_and(other) {
                self.error(format!("Conflicting LED thresholds for {topic}"));
            }
            if name.is_empty() {
                self.error(format!("LED {index} needs a name"));
            }
            if usize::from(index) >= MAX_LEDS {
                self.error(format!("LED '{name}' needs an index below {MAX_LEDS}"));
            }
            if !(0.0..=1.0).contains(&led.threshold) {
                self.error(format!("LED '{name}' needs a threshold from 0 to 1"));
            }
            if led.button.is_some_and(|b| usize::from(b) >= MAX_BUTTONS) {
                self.error(format!("LED '{name}' is in a button that does not exist"));
            }
        }
    }

    fn gauges(&mut self, gauges: &[DashboardGauge]) {
        for (i, gauge) in gauges.iter().enumerate() {
            let name = &gauge.name;
            if name.is_empty() {
                self.error(format!("Gauge {} needs a name", i + 1));
            }
            if gauge.decimals > 4 {
                self.error(format!("Gauge '{name}' can have 4 decimals at most"));
            }
        }
    }

    fn screen_controls(&mut self, profile: &ControllerProfile) {
        let shown = profile.visible_controls().count();
        if shown > MAX_CONTROLS {
            self.error(format!(
                "Max {MAX_CONTROLS} screen controls allowed, found {shown}"
            ));
        }
        for (i, control) in profile.screen_controls.iter().enumerate() {
            let label = &control.label;
            if label.is_empty() {
                self.error(format!("Screen control {} needs a name", i + 1));
            }
            self.fits(label, MAX_LABEL);
            for option in &control.options {
                self.fits(&option.label, MAX_VALUE);
            }
            let (kind, options) = (control.control_type, control.options.len());
            let enough = match kind {
                ControlType::Toggle | ControlType::Momentary => options == 2,
                ControlType::Choice => options >= 2,
            };
            if !enough {
                self.error(format!(
                    "Screen control '{label}' is not valid: type '{kind}' with {options} options"
                ));
            }
        }
    }

    /// A name on the screen of the desk.
    fn fits(&mut self, name: &str, most: usize) {
        if name.chars().count() > most {
            self.error(format!("The name '{name}' is longer than {most} letters"));
        }
    }

    /// An empty topic is a control without MQTT; a bare field name reaches nothing.
    fn topics(&mut self, profile: &ControllerProfile) {
        let mut topics: Vec<(&str, &str)> = Vec::new();
        topics.extend(profile.axes.iter().map(|a| (&*a.name, &*a.mqtt_topic)));
        topics.extend(profile.buttons.iter().map(|b| (&*b.name, &*b.mqtt_topic)));
        for button in &profile.buttons {
            let extra = &button.extra;
            let used = [&extra.state_topic, &extra.off_topic];
            let used = used.into_iter().filter(|t| !t.is_empty());
            let more = extra.also.iter().chain(used);
            topics.extend(more.map(|topic| (&*button.name, &**topic)));
        }
        topics.extend(profile.leds.iter().map(|l| (&*l.name, &*l.mqtt_topic)));
        topics.extend(profile.gauges.iter().map(|g| (&*g.name, &*g.mqtt_topic)));
        let controls = profile.screen_controls.iter();
        topics.extend(controls.map(|c| (&*c.label, &*c.mqtt_topic)));
        for (name, topic) in topics {
            if topic.is_empty() {
                self.warning(format!("'{name}' has no MQTT topic"));
            } else if !topic.contains('/') {
                self.warning(format!(
                    "'{name}' needs a full MQTT topic (category/field), found '{topic}'"
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::controller_profile::tests::BUNDLED;

    #[test]
    fn every_bundled_profile_can_be_saved() {
        for json in BUNDLED {
            let profile: ControllerProfile = serde_json::from_str(json).unwrap();
            let errors = validate(&profile).errors;
            assert!(errors.is_empty(), "{}: {errors:?}", profile.name);
        }
    }

    #[test]
    fn unassigned_axes_and_lamps_with_the_same_threshold_can_coexist() {
        let mut p: ControllerProfile =
            serde_json::from_str(include_str!("../../../../profiles/impuls2-desk.json")).unwrap();
        p.axes[0].mqtt_topic.clear();
        p.axes[1].mqtt_topic.clear();
        p.leds[1].mqtt_topic = p.leds[0].mqtt_topic.clone();
        p.leds[1].threshold = p.leds[0].threshold;
        assert!(validate(&p).is_valid);
    }

    #[test]
    fn each_fault_is_found() {
        type Break = fn(&mut ControllerProfile);
        let faults: [(&str, Break); 15] = [
            ("Locomotive required", |p| p.locomotive.clear()),
            ("Profile must have", |p| {
                p.axes.clear();
                p.buttons.clear();
            }),
            ("Axis 0 needs", |p| p.axes[0].name.clear()),
            ("Button 0 needs", |p| p.buttons[0].name.clear()),
            ("Duplicate axis", |p| p.axes[1].index = p.axes[0].index),
            ("Duplicate axis topic", |p| {
                p.axes[1].mqtt_topic = p.axes[0].mqtt_topic.clone()
            }),
            ("Conflicting LED thresholds", |p| {
                p.leds[1].mqtt_topic = p.leds[0].mqtt_topic.clone();
                p.leds[1].threshold = 0.8;
                p.leds[0].threshold = 0.2;
            }),
            ("Duplicate button", |p| {
                p.buttons[1].index = p.buttons[0].index
            }),
            ("LED 0 needs", |p| p.leds[0].name.clear()),
            ("needs an index below 24", |p| p.leds[0].index = 24),
            ("threshold", |p| p.leds[0].threshold = 1.5),
            ("does not exist", |p| p.leds[0].button = Some(64)),
            ("4 decimals", |p| p.gauges[0].decimals = 5),
            ("longer than 16", |p| {
                p.screen_controls[0].label = "x".repeat(17)
            }),
            ("longer than 8", |p| {
                p.screen_controls[0].options[0].label = "x".repeat(9)
            }),
        ];
        for (message, fault) in faults {
            let json = include_str!("../../../../profiles/impuls2-desk.json");
            let mut profile: ControllerProfile = serde_json::from_str(json).unwrap();
            fault(&mut profile);
            let errors = validate(&profile).errors;
            assert!(
                errors.iter().any(|e| e.contains(message)),
                "{message}: {errors:?}"
            );
        }
    }

    /// The spelling the editor took before. An unknown type does not load.
    #[test]
    fn a_button_type_is_known() {
        use crate::models::ButtonType;
        let read = |text: &str| serde_json::from_value::<ButtonType>(text.into()).ok();
        assert_eq!(read("Momentary"), Some(ButtonType::Momentary));
        assert_eq!(read("momentary"), Some(ButtonType::Momentary));
        assert_eq!(read("Foo"), None);
    }

    /// A lamp of an unknown colour still shows.
    #[test]
    fn an_unknown_colour_is_white() {
        use crate::models::LampColor;
        let read = |text: &str| serde_json::from_value::<LampColor>(text.into()).unwrap();
        assert_eq!(
            [read("red"), read("cyan")],
            [LampColor::Red, LampColor::White]
        );
    }
}
