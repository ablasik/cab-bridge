//! The buttons of a profile.

use crate::i18n::Value;
use crate::number::byte;
use cab_bridge::models::{ButtonExtra, ButtonMapping, ButtonType, ControllerProfile, MAX_BUTTONS};
use cab_bridge_ui as kit;
use cab_bridge_ui::Choice;
use egui::Ui;

use super::fields::{after_removal, example, free_index};
use crate::desk_buttons::name_of;
use crate::i18n::{self, tr};
use cab_bridge_ui::form::{
    Entry, any_number, choose, empty, entry, head, label_of, number, text, text_row,
};

const TYPES: [Choice<ButtonType>; 6] = [
    Choice::new(ButtonType::Momentary, /* tr */ "Momentary"),
    Choice::new(ButtonType::Toggle, /* tr */ "Toggle"),
    Choice::new(ButtonType::ThreePositionUp, /* tr */ "3-position, up"),
    Choice::new(
        ButtonType::ThreePositionDown,
        /* tr */ "3-position, down",
    ),
    Choice::new(ButtonType::Set, /* tr */ "Only when pressed"),
    Choice::new(ButtonType::Switch, /* tr */ "On and off in turns"),
];

pub fn show(ui: &mut Ui, d: &mut ControllerProfile, open: &mut Option<usize>) {
    let count = i18n::format(
        "{n}/{max} buttons",
        &[
            Value::new("n", &d.buttons.len().to_string()),
            Value::new("max", &MAX_BUTTONS.to_string()),
        ],
    );
    if head(ui, &count, tr("Add Button"), d.buttons.len() < MAX_BUTTONS) {
        let index = free_index(d.buttons.iter().map(|b| b.index));
        d.buttons.push(ButtonMapping {
            index,
            name: String::new(),
            button_type: ButtonType::Momentary,
            mqtt_topic: String::new(),
            value_off: 0.0,
            value_on: 1.0,
            extra: ButtonExtra::default(),
        });
    }
    let mut removed = None;
    for (at, button) in d.buttons.iter_mut().enumerate() {
        ui.push_id(at, |ui| {
            cab_bridge_ui::frame(ui, |ui| {
                let values = if button.button_type == ButtonType::Set {
                    button.value_on.to_string()
                } else {
                    format!("{}/{}", button.value_off, button.value_on)
                };
                let kind = tr(label_of(button.button_type, &TYPES)).to_owned();
                // Where it is on the desk, in the words of the page Buttons.
                let place = Some(name_of(button.index, true)).filter(|p| *p != button.name);
                let details: Vec<_> = place.into_iter().chain([kind, values]).collect();
                let index = Some(button.index);
                if entry(
                    ui,
                    open,
                    &Entry {
                        at,
                        index,
                        name: &button.name,
                        details: &details,
                    },
                ) {
                    removed = Some(at);
                }
                if *open == Some(at) {
                    fields(ui, button);
                }
            });
        });
    }
    if let Some(at) = removed {
        d.buttons.remove(at);
        *open = after_removal(*open, at);
    }
    if d.buttons.is_empty() {
        empty(ui, tr("No buttons configured"));
    }
}

fn fields(ui: &mut Ui, button: &mut ButtonMapping) {
    cab_bridge_ui::line(ui);
    ui.columns_const(|[left, right]| {
        {
            let ui = &mut *left;
            text_row(ui, tr("Name"), &mut button.name, "");
        }
        {
            let ui = &mut *right;
            kit::row(ui, tr("Index"), |ui| {
                number(ui, &mut button.index, 0..=byte(MAX_BUTTONS - 1), 0.1);
            });
        }
        {
            let ui = &mut *left;
            kit::row(ui, tr("Type"), |ui| {
                choose(ui, "type", &mut button.button_type, &TYPES);
            });
        }
        {
            let ui = &mut *right;
            let hint = example("physics_input_general/horn_signal");
            let topic = kit::row(ui, tr("MQTT Topic"), |ui| {
                text(ui, &mut button.mqtt_topic, &hint, None)
            });
            if topic.changed() {
                // They belong to the old topic.
                button.extra.role = None;
                button.extra.also.clear();
                button.extra.off_topic.clear();
                button.extra.rest = None;
            }
        }
        // A switch has its state topic on the left, and On before Off.
        let [off, on] = if button.button_type == ButtonType::Switch {
            text_row(left, tr("State topic"), &mut button.extra.state_topic, "");
            [right, left]
        } else {
            [left, right]
        };
        {
            let ui = off;
            kit::row(ui, tr("Value Off"), |ui| {
                any_number(ui, &mut button.value_off)
            });
        }
        {
            let ui = on;
            kit::row(ui, tr("Value On"), |ui| {
                any_number(ui, &mut button.value_on)
            });
        }
    });
}
