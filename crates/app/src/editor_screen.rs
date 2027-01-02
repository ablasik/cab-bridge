//! The functions operated from the controller's own screen.

use crate::i18n::Value;
use cab_bridge::models::{ControlType, ControllerProfile, ScreenControl, ScreenOption};
use cab_bridge_ui as kit;
use cab_bridge_ui::Choice;
use egui::{Ui, vec2};
use egui_lucide::Lucide;

use super::fields::example;
use crate::i18n::{self, tr};
use cab_bridge_ui::form::{any_number, choose, head, remove_button, text};
use cab_bridge_ui::icon_button;
use cab_bridge_ui::note;

/// Limits of the controller's screen (crates/firmware/src/telemetry.rs).
const MAX_CONTROLS: usize = 32;
const MAX_LABEL: usize = 16;
const MAX_VALUE: usize = 8;

const TYPES: [Choice<ControlType>; 3] = [
    Choice::new(ControlType::Toggle, /* tr */ "On/off"),
    Choice::new(ControlType::Momentary, /* tr */ "Push"),
    Choice::new(ControlType::Choice, /* tr */ "Choice"),
];

fn new_control() -> ScreenControl {
    let option = |label: &str, value| ScreenOption {
        label: label.into(),
        value,
    };
    ScreenControl {
        label: String::new(),
        control_type: ControlType::Toggle,
        mqtt_topic: String::new(),
        role: None,
        options: vec![option(tr("Off"), 0.0), option(tr("On"), 1.0)],
        highest: None,
        confirm: false,
        hidden: false,
    }
}

pub fn show(ui: &mut Ui, d: &mut ControllerProfile) {
    let controls = &mut d.screen_controls;
    let count = i18n::format(
        "{n}/{max} functions on the controller's screen",
        &[
            Value::new("n", &controls.len().to_string()),
            Value::new("max", &MAX_CONTROLS.to_string()),
        ],
    );
    if head(
        ui,
        &count,
        tr("Add function"),
        controls.len() < MAX_CONTROLS,
    ) {
        controls.push(new_control());
    }
    let mut removed = None;
    for (at, control) in controls.iter_mut().enumerate() {
        ui.push_id(at, |ui| {
            cab_bridge_ui::frame(ui, |ui| {
                if first_line(ui, control) {
                    removed = Some(at);
                }
                options(ui, control);
            });
        });
    }
    if let Some(at) = removed {
        controls.remove(at);
    }
}

fn caption(ui: &mut Ui, width: f32, text: &str, add: impl FnOnce(&mut Ui) -> egui::Response) {
    ui.allocate_ui(vec2(width, 60.0), |ui| {
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.spacing_mut().combo_width = width;
            let text = egui::RichText::new(text).size(kit::size::NOTE);
            let id = ui.label(text).id;
            add(ui).labelled_by(id);
        });
    });
}

/// Label, type and topic. True when the function is to be removed.
fn first_line(ui: &mut Ui, control: &mut ScreenControl) -> bool {
    ui.horizontal(|ui| {
        caption(ui, 150.0, tr("Label"), |ui| {
            text(ui, &mut control.label, tr("e.g. Wiper"), Some(MAX_LABEL))
        });
        caption(ui, 130.0, tr("Type"), |ui| {
            let response = choose(ui, "type", &mut control.control_type, &TYPES);
            // Only a choice has more than two values.
            if control.control_type != ControlType::Choice {
                control.options.truncate(2);
            }
            response
        });
        let width = (ui.available_width() - 40.0).max(120.0);
        caption(ui, width, tr("MQTT Topic"), |ui| {
            let hint = example("physics_input_impuls/wiper");
            let topic = text(ui, &mut control.mqtt_topic, &hint, None);
            if topic.changed() {
                control.role = None;
                control.highest = None;
            }
            topic
        });
        let name = if control.label.is_empty() {
            tr("function")
        } else {
            &control.label
        };
        let remove = i18n::format("Remove {name}", &[Value::new("name", name)]);
        // Beside the fields, not beside their names.
        ui.vertical(|ui| {
            ui.add_space(24.0);
            remove_button(ui, &remove).clicked()
        })
        .inner
    })
    .inner
}

fn options(ui: &mut Ui, control: &mut ScreenControl) {
    kit::controls_wrapped(ui, |ui| {
        let momentary = control.control_type == ControlType::Momentary;
        let many = control.options.len() > 2;
        let mut removed = None;
        for (at, option) in control.options.iter_mut().enumerate() {
            let number_of = (at + 1).to_string();
            if momentary {
                note(
                    ui,
                    if at == 0 {
                        tr("Released")
                    } else {
                        tr("Pressed")
                    },
                );
            } else {
                ui.allocate_ui(vec2(96.0, 36.0), |ui| {
                    let name = i18n::format("Name of value {n}", &[Value::new("n", &number_of)]);
                    let field = text(ui, &mut option.label, "", Some(MAX_VALUE));
                    field.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::TextInput, true, &name)
                    });
                });
            }
            let name = i18n::format("Value {n}", &[Value::new("n", &number_of)]);
            let value = any_number(ui, &mut option.value);
            value.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, &name));
            if many {
                let name =
                    i18n::format("Remove value {name}", &[Value::new("name", &option.label)]);
                if icon_button(ui, Lucide::X, &name, cab_bridge_ui::Palette::get().ink).clicked() {
                    removed = Some(at);
                }
            }
        }
        if let Some(at) = removed {
            control.options.remove(at);
        }
        if control.control_type == ControlType::Choice
            && kit::button(ui, tr("Add value"), kit::Button::Normal).clicked()
        {
            control.options.push(ScreenOption {
                label: String::new(),
                value: 0.0,
            });
        }
        kit::checkbox(ui, tr("Ask first"), &mut control.confirm);
    });
}
