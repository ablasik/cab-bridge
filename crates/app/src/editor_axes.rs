//! The levers of a profile, with the starting values by their type.

use crate::i18n::Value;
use crate::number::byte;
use cab_bridge::models::{AxisMapping, ControllerProfile, MAX_AXES, ManipulatorType};
use cab_bridge_ui as kit;
use cab_bridge_ui::Choice;
use egui::Ui;

use super::fields::{after_removal, example, free_index};
use crate::i18n::{self, tr};
use cab_bridge_ui::form::{
    Entry, any_number, choose, empty, entry, head, label_of, number, optional, pick, text, text_row,
};

const TYPES: [Choice<ManipulatorType>; 3] = [
    Choice::new(ManipulatorType::Universal, /* tr */ "Universal"),
    Choice::new(ManipulatorType::Kombihebel, /* tr */ "Kombihebel"),
    Choice::new(ManipulatorType::Stepped, /* tr */ "Stepped"),
];

/// Starting values for a lever, by its type.
struct Preset {
    kind: ManipulatorType,
    label: &'static str,
    name: &'static str,
    min: f64,
    max: f64,
    steps: u32,
    step_labels: &'static [&'static str],
    neutral: Option<f64>,
}

const PRESETS: [Preset; 6] = [
    Preset {
        kind: ManipulatorType::Universal,
        label: /* tr */ "Throttle EU07 (0–43)",
        name: /* tr */ "Throttle",
        min: 0.0,
        max: 43.0,
        steps: 43,
        step_labels: &[],
        neutral: Some(0.0),
    },
    Preset {
        kind: ManipulatorType::Universal,
        label: /* tr */ "Shunt Regulator (0–6)",
        name: /* tr */ "Shunt Regulator",
        min: 0.0,
        max: 6.0,
        steps: 6,
        step_labels: &[],
        neutral: None,
    },
    Preset {
        kind: ManipulatorType::Universal,
        label: /* tr */ "AFB (0.0–1.0)",
        name: /* tr */ "AFB",
        min: 0.0,
        max: 1.0,
        steps: 0,
        step_labels: &[],
        neutral: None,
    },
    Preset {
        kind: ManipulatorType::Kombihebel,
        label: /* tr */ "Drive/Brake (−1 to 1)",
        name: /* tr */ "Drive/Brake",
        min: -1.0,
        max: 1.0,
        steps: 0,
        step_labels: &[],
        neutral: None,
    },
    Preset {
        kind: ManipulatorType::Stepped,
        label: /* tr */ "Train Brake EU07 (9 pos)",
        name: /* tr */ "Train Brake",
        min: 0.0,
        max: 8.0,
        steps: 9,
        step_labels: &[
            /* tr */ "Off",
            /* tr */ "Fill",
            /* tr */ "Drive",
            /* tr */ "Initial",
            /* tr */ "Stage 1",
            /* tr */ "Stage 2",
            /* tr */ "Full Svc",
            /* tr */ "Re-apply",
            /* tr */ "Emergency",
        ],
        neutral: None,
    },
    Preset {
        kind: ManipulatorType::Stepped,
        label: /* tr */ "Brake Valve generic (12 pos)",
        name: /* tr */ "Brake Valve",
        min: 0.0,
        max: 11.0,
        steps: 12,
        step_labels: &[
            /* tr */ "Release",
            /* tr */ "Running",
            /* tr */ "Lap",
            /* tr */ "Apply 1",
            /* tr */ "Apply 2",
            /* tr */ "Apply 3",
            /* tr */ "Apply 4",
            /* tr */ "Apply 5",
            /* tr */ "Apply 6",
            /* tr */ "Apply 7",
            /* tr */ "Full Svc",
            /* tr */ "Emergency",
        ],
        neutral: None,
    },
];

fn apply(axis: &mut AxisMapping, preset: &Preset) {
    axis.name = tr(preset.name).into();
    axis.manipulator_type = preset.kind;
    (axis.output_min, axis.output_max, axis.steps) = (preset.min, preset.max, preset.steps);
    axis.step_labels = preset.step_labels.iter().map(|l| tr(l).into()).collect();
    // The others belong to the old range.
    (axis.neutral, axis.off_below) = (preset.neutral, None);
    axis.step_values.clear();
    axis.plate = Some(String::new());
}

fn new_axis(index: u8) -> AxisMapping {
    AxisMapping {
        index,
        name: String::new(),
        mqtt_topic: String::new(),
        role: None,
        output_min: 0.0,
        output_max: 43.0,
        steps: 43,
        inverted: false,
        step_labels: Vec::new(),
        step_values: Vec::new(),
        neutral: None,
        off_below: None,
        plate: None,
        manipulator_type: ManipulatorType::Universal,
    }
}

pub fn show(ui: &mut Ui, d: &mut ControllerProfile, open: &mut Option<usize>) {
    let count = i18n::format(
        "{n}/{max} levers",
        &[
            Value::new("n", &d.axes.len().to_string()),
            Value::new("max", &MAX_AXES.to_string()),
        ],
    );
    if head(ui, &count, tr("Add lever"), d.axes.len() < MAX_AXES) {
        let index = free_index(d.axes.iter().map(|a| a.index));
        d.axes.push(new_axis(index));
    }
    let mut removed = None;
    for (at, axis) in d.axes.iter_mut().enumerate() {
        ui.push_id(at, |ui| {
            cab_bridge_ui::frame(ui, |ui| {
                let kind = label_of(axis.manipulator_type, &TYPES);
                let range = i18n::format(
                    "{min} to {max}",
                    &[
                        Value::new("min", &axis.output_min.to_string()),
                        Value::new("max", &axis.output_max.to_string()),
                    ],
                );
                let details = [tr(kind).to_owned(), range];
                if entry(
                    ui,
                    open,
                    &Entry {
                        at,
                        index: Some(axis.index),
                        name: &axis.name,
                        details: &details,
                    },
                ) {
                    removed = Some(at);
                }
                if *open == Some(at) {
                    fields(ui, axis);
                }
            });
        });
    }
    if let Some(at) = removed {
        d.axes.remove(at);
        *open = after_removal(*open, at);
    }
    if d.axes.is_empty() {
        empty(ui, tr("No levers configured"));
    }
}

fn fields(ui: &mut Ui, axis: &mut AxisMapping) {
    cab_bridge_ui::line(ui);
    ui.columns_const(|[left, right]| {
        {
            let ui = &mut *left;
            kit::row(ui, tr("Manipulator Type"), |ui| {
                choose(ui, "type", &mut axis.manipulator_type, &TYPES);
            });
        }
        {
            let ui = &mut *right;
            kit::row(ui, tr("Preset"), |ui| {
                let own: Vec<&Preset> = PRESETS
                    .iter()
                    .filter(|p| p.kind == axis.manipulator_type)
                    .collect();
                let mut labels: Vec<&str> = own.iter().map(|p| tr(p.label)).collect();
                if own.is_empty() {
                    labels.push(tr("No presets for this type"));
                }
                let chosen = pick(ui, "preset", tr("Apply preset"), &labels);
                if let Some(preset) = chosen.and_then(|i| own.get(i)) {
                    apply(axis, preset);
                }
            });
        }
    });
    ui.columns_const(|[left, right]| {
        {
            let ui = &mut *left;
            text_row(ui, tr("Name"), &mut axis.name, "");
        }
        {
            let ui = &mut *right;
            kit::row(ui, tr("Index"), |ui| {
                number(ui, &mut axis.index, 0..=byte(MAX_AXES - 1), 0.1);
            });
        }
        {
            let ui = &mut *left;
            kit::row(ui, tr("Output Min"), |ui| {
                any_number(ui, &mut axis.output_min)
            });
        }
        {
            let ui = &mut *right;
            kit::row(ui, tr("Output Max"), |ui| {
                any_number(ui, &mut axis.output_max)
            });
        }
        {
            let ui = &mut *left;
            kit::row(ui, tr("Steps"), |ui| {
                number(ui, &mut axis.steps, 0..=u32::MAX, 0.1);
            });
        }
        {
            let ui = &mut *right;
            let hint = example("physics_input_general/drive_handle");
            let topic = kit::row(ui, tr("MQTT Topic"), |ui| {
                text(ui, &mut axis.mqtt_topic, &hint, None)
            });
            if topic.changed() {
                axis.role = None;
            }
        }
        {
            let ui = &mut *left;
            kit::row(ui, tr("Neutral"), |ui| {
                optional(ui, &mut axis.neutral, tr("None"));
            });
        }
        {
            let ui = &mut *right;
            kit::row(ui, tr("Off below"), |ui| {
                optional(ui, &mut axis.off_below, tr("None"));
            });
        }
        plate_row(left, axis);
    });
    kit::checkbox(ui, tr("Inverted"), &mut axis.inverted);
}

fn plate_row(ui: &mut Ui, axis: &mut AxisMapping) {
    let mut plate = axis.plate.clone().unwrap_or_default();
    let field = kit::row(ui, tr("Scale plate"), |ui| {
        text(ui, &mut plate, &example("N2"), None)
    });
    if field.changed() {
        axis.plate = Some(plate.trim().to_uppercase());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_takes_the_plate_of_the_old_lever_out() {
        let mut axis = new_axis(0);
        axis.plate = Some("N2".into());
        apply(&mut axis, &PRESETS[0]);
        assert_eq!(axis.plate.as_deref(), Some(""));
    }

    /// The drive lever of a desk rests in the middle.
    #[test]
    fn no_preset_gives_power_at_neutral() {
        for preset in &PRESETS {
            let mut axis = new_axis(0);
            apply(&mut axis, preset);
            if preset.name == "Throttle" || preset.name == "Drive/Brake" {
                axis.mqtt_topic = "physics_input_general/drive_handle".into();
                let middle = axis.output_value(0.5);
                assert_eq!(axis.power_off(), Some(middle), "{}", preset.label);
            } else {
                assert_eq!(axis.neutral, None, "{}", preset.label);
            }
        }
    }
}
