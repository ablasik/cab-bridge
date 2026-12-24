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

pub fn validate(profile: &ControllerProfile) -> ValidationResult {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    if profile.name.is_empty() {
        errors.push("Profile name is required".to_string());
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
    if leds_len > 24 {
        errors.push(format!("Max 24 LEDs allowed, found {leds_len}"));
    }

    // Check for duplicate axis indices
    let mut seen_axes = std::collections::HashSet::new();
    for axis in &profile.axes {
        if !seen_axes.insert(axis.index) {
            let idx = axis.index;
            errors.push(format!("Duplicate axis index: {idx}"));
        }
    }

    for axis in &profile.axes {
        let name = &axis.name;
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
    for button in &profile.buttons {
        if usize::from(button.index) >= MAX_BUTTONS {
            let name = &button.name;
            errors.push(format!(
                "Button '{name}' needs an index below {MAX_BUTTONS}"
            ));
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
    for control in &profile.screen_controls {
        let options = control.options.len();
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
