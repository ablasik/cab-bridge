use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::models::{ControllerProfile, MAX_AXES, MAX_BUTTONS};
use crate::serial::menu::MAX_CONTROLS;

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    if profile.name.is_empty() {
        errors.push("Profile name is required".to_string());
    }
    if profile.locomotive.is_empty() {
        errors.push("Locomotive required".to_string());
    }
    if profile.axes.is_empty() && profile.buttons.is_empty() {
        errors.push("Profile must have at least 1 axis or button".to_string());
    }

    let axes_len = profile.axes.len();
    if axes_len > MAX_AXES {
        errors.push(format!("Max {MAX_AXES} axes allowed, found {axes_len}"));
    }

    let buttons_len = profile.buttons.len();
    if buttons_len > MAX_BUTTONS {
        errors.push(format!(
            "Max {MAX_BUTTONS} buttons allowed, found {buttons_len}"
        ));
    }

    let leds_len = profile.leds.len();
    if leds_len > MAX_LEDS {
        errors.push(format!("Max {MAX_LEDS} LEDs allowed, found {leds_len}"));
    }

    let mut seen = HashSet::new();
    let mut axis_topics = HashSet::new();
    for axis in &profile.axes {
        if !axis.mqtt_topic.is_empty() && !axis_topics.insert(&axis.mqtt_topic) {
            errors.push(format!("Duplicate axis topic: {}", axis.mqtt_topic));
        }
        let (name, idx) = (&axis.name, axis.index);
        if !seen.insert(idx) {
            errors.push(format!("Duplicate axis index: {idx}"));
        }
        if name.is_empty() {
            errors.push(format!("Axis {idx} needs a name"));
        }
        if usize::from(axis.index) >= MAX_AXES {
            errors.push(format!("Axis '{name}' needs an index below {MAX_AXES}"));
        }
        // A labelled lever counts its positions, another one has a value.
        let (from, to) = match axis.step_labels.len() {
            0 | 1 => (axis.output_min, axis.output_max),
            labels => (0.0, labels as f64 - 1.0),
        };
        if (axis.neutral).is_some_and(|n| !(from.min(to)..=from.max(to)).contains(&n)) {
            errors.push(format!(
                "Axis '{name}' has its neutral position outside the travel"
            ));
        }
    }
    let mut seen = HashSet::new();
    for button in &profile.buttons {
        let (name, idx) = (&button.name, button.index);
        if !seen.insert(idx) {
            errors.push(format!("Duplicate button index: {idx}"));
        }
        if name.is_empty() {
            errors.push(format!("Button {idx} needs a name"));
        }
        if usize::from(idx) >= MAX_BUTTONS {
            errors.push(format!(
                "Button '{name}' needs an index below {MAX_BUTTONS}"
            ));
        }
    }

    // Lamp state is shared by MQTT topic in the simulator and on the desk.
    let mut thresholds = std::collections::HashMap::new();
    for led in &profile.leds {
        if !led.mqtt_topic.is_empty()
            && thresholds
                .insert(&led.mqtt_topic, led.threshold)
                .is_some_and(|old| old != led.threshold)
        {
            errors.push(format!("Conflicting LED thresholds for {}", led.mqtt_topic));
        }
        let (name, idx) = (&led.name, led.index);
        if name.is_empty() {
            errors.push(format!("LED {idx} needs a name"));
        }
        if usize::from(idx) >= MAX_LEDS {
            errors.push(format!("LED '{name}' needs an index below {MAX_LEDS}"));
        }
        if !(0.0..=1.0).contains(&led.threshold) {
            errors.push(format!("LED '{name}' needs a threshold from 0 to 1"));
        }
        if led.button.is_some_and(|b| usize::from(b) >= MAX_BUTTONS) {
            errors.push(format!("LED '{name}' is in a button that does not exist"));
        }
    }
    for (i, gauge) in profile.gauges.iter().enumerate() {
        let name = &gauge.name;
        if name.is_empty() {
            errors.push(format!("Gauge {} needs a name", i + 1));
        }
        if gauge.decimals > 4 {
            errors.push(format!("Gauge '{name}' can have 4 decimals at most"));
        }
        for zone in &gauge.zones {
            let severity = &zone.severity;
            if !["normal", "warning", "critical"].contains(&severity.as_str()) {
                errors.push(format!("Gauge '{name}' has an unknown zone '{severity}'"));
            }
        }
    }

    // Validate manipulator type
    let valid_types = ["universal", "kombihebel", "stepped"];
    for axis in &profile.axes {
        if !valid_types.contains(&axis.manipulator_type.as_str()) {
            let name = &axis.name;
            let mt = &axis.manipulator_type;
            errors.push(format!(
                "Axis '{name}' has invalid manipulatorType '{mt}'. Valid: {valid_types:?}"
            ));
        }
        if !axis.step_values.is_empty() && axis.step_values.len() != axis.step_labels.len() {
            let name = &axis.name;
            errors.push(format!("Axis '{name}' needs one stepValue for each label"));
        }
        // Stepped axes should have step labels
        if axis.manipulator_type == "stepped" && axis.step_labels.is_empty() {
            let name = &axis.name;
            warnings.push(format!("Stepped axis '{name}' has no stepLabels"));
        }
    }

    let controls = profile.visible_controls().count();
    if controls > MAX_CONTROLS {
        errors.push(format!(
            "Max {MAX_CONTROLS} screen controls allowed, found {controls}"
        ));
    }
    for (i, control) in profile.screen_controls.iter().enumerate() {
        let (label, options) = (&control.label, control.options.len());
        if label.is_empty() {
            errors.push(format!("Screen control {} needs a name", i + 1));
        }
        if label.chars().count() > MAX_LABEL {
            errors.push(format!(
                "The name '{label}' is longer than {MAX_LABEL} letters"
            ));
        }
        for option in &control.options {
            let value = &option.label;
            if value.chars().count() > MAX_VALUE {
                errors.push(format!(
                    "The name '{value}' is longer than {MAX_VALUE} letters"
                ));
            }
        }
        let fits = match control.control_type.as_str() {
            "toggle" | "momentary" => options == 2,
            "choice" => options >= 2,
            _ => false,
        };
        if !fits {
            errors.push(format!(
                "Screen control '{}' is not valid: type '{}' with {options} options",
                control.label, control.control_type
            ));
        }
    }

    // An empty topic is a control without MQTT; a bare field name reaches nothing.
    let topics = (profile.axes.iter().map(|a| (&a.name, &a.mqtt_topic)))
        .chain(profile.buttons.iter().map(|b| (&b.name, &b.mqtt_topic)))
        .chain((profile.buttons.iter()).flat_map(|b| {
            let extra = [&b.extra.state_topic, &b.extra.off_topic];
            let used = extra.into_iter().filter(|t| !t.is_empty());
            b.extra.also.iter().chain(used).map(|t| (&b.name, t))
        }))
        .chain(profile.leds.iter().map(|l| (&l.name, &l.mqtt_topic)))
        .chain(profile.gauges.iter().map(|g| (&g.name, &g.mqtt_topic)))
        .chain((profile.screen_controls.iter()).map(|c| (&c.label, &c.mqtt_topic)));
    for (name, topic) in topics {
        if topic.is_empty() {
            warnings.push(format!("'{name}' has no MQTT topic"));
        } else if !topic.contains('/') {
            warnings.push(format!(
                "'{name}' needs a full MQTT topic (category/field), found '{topic}'"
            ));
        }
    }

    ValidationResult {
        is_valid: errors.is_empty(),
        errors,
        warnings,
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
        let faults: [(&str, Break); 16] = [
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
            ("unknown zone", |p| {
                p.gauges[0].zones[0].severity = "red".into()
            }),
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
}
