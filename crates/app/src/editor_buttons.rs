//! The buttons of a profile.

use crate::number::byte;
use dragon_bridge::models::{
    ButtonExtra, ButtonMapping, ButtonType, ControllerProfile, MAX_BUTTONS,
};
use dragon_bridge_ui as kit;
use egui::Ui;

use super::fields::*;
use crate::i18n::{self, tr};

const TYPES: [(ButtonType, &str); 6] = [
    (ButtonType::Momentary, /* tr */ "Momentary"),
    (ButtonType::Toggle, /* tr */ "Toggle"),
    (ButtonType::ThreePositionUp, /* tr */ "3-position, up"),
    (
        ButtonType::ThreePositionDown,
        /* tr */ "3-position, down",
    ),
    (ButtonType::Set, /* tr */ "Only when pressed"),
    (ButtonType::Switch, /* tr */ "On and off in turns"),
];

fn type_at(kind: ButtonType) -> usize {
    TYPES.iter().position(|t| t.0 == kind).unwrap_or(0)
}

pub fn show(ui: &mut Ui, d: &mut ControllerProfile, open: &mut Option<usize>) {
    let count = i18n::format(
        "{n}/{max} buttons",
        &[
            ("n", &d.buttons.len().to_string()),
            ("max", &MAX_BUTTONS.to_string()),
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
            card(ui, |ui| {
                let values = if button.button_type == ButtonType::Set {
                    button.value_on.to_string()
                } else {
                    format!("{}/{}", button.value_off, button.value_on)
                };
                let kind = tr(TYPES[type_at(button.button_type)].1).to_owned();
                let index = Some(button.index);
                if entry(ui, open, at, index, &button.name, &[kind, values]) {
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
        if *open == Some(at) {
            *open = None;
        }
    }
    if d.buttons.is_empty() {
        empty(ui, tr("No buttons configured"));
    }
}

fn fields(ui: &mut Ui, button: &mut ButtonMapping) {
    ui.separator();
    ui.columns(2, |c| {
        {
            let ui = &mut c[0];
            text_row(ui, tr("Name"), &mut button.name, "");
        }
        {
            let ui = &mut c[1];
            kit::row(ui, tr("Index"), |ui| {
                number(ui, &mut button.index, 0..=byte(MAX_BUTTONS - 1), 0.1);
            });
        }
        {
            let ui = &mut c[0];
            kit::row(ui, tr("Type"), |ui| {
                let labels = TYPES.map(|t| tr(t.1));
                let mut chosen = type_at(button.button_type);
                kit::dropdown(ui, "type", &mut chosen, &labels);
                button.button_type = TYPES[chosen].0;
            });
        }
        {
            let ui = &mut c[1];
            let hint = example("physics_input_general/horn_signal");
            let topic = kit::row(ui, tr("MQTT Topic"), |ui| {
                text(ui, &mut button.mqtt_topic, &hint, None)
            });
            if topic.changed() {
                // They belong to the old topic.
                button.extra.also.clear();
                button.extra.off_topic.clear();
                button.extra.rest = None;
            }
        }
        let mut side = 0;
        if button.button_type == ButtonType::Switch {
            {
                let ui = &mut c[0];
                text_row(ui, tr("State topic"), &mut button.extra.state_topic, "");
            }
            side = 1;
        }
        {
            let ui = &mut c[side];
            kit::row(ui, tr("Value Off"), |ui| {
                any_number(ui, &mut button.value_off)
            });
        }
        {
            let ui = &mut c[1 - side];
            kit::row(ui, tr("Value On"), |ui| {
                any_number(ui, &mut button.value_on)
            });
        }
    });
}
