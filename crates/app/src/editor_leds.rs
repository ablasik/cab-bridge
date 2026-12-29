//! The lamps of a profile, one row for each.

use crate::number::{byte, index as index_of};
use dragon_bridge::models::{ControllerProfile, LampColor, LedMapping, MAX_BUTTONS};
use egui::{Id, Response, Ui, vec2};

use super::fields::*;
use crate::i18n::{self, tr};
use crate::widgets::note;

/// MAX_LEDS in crates/bridge/src/profile/validator.rs.
const MAX_LEDS: usize = 24;
const COLORS: [(LampColor, &str); 6] = [
    (LampColor::Red, /* tr */ "red"),
    (LampColor::Orange, /* tr */ "orange"),
    (LampColor::Yellow, /* tr */ "yellow"),
    (LampColor::Green, /* tr */ "green"),
    (LampColor::Blue, /* tr */ "blue"),
    (LampColor::White, /* tr */ "white"),
];
const GAP: f32 = 8.0;

/// Index, name, topic, threshold, colour, button, remove.
fn widths(all: f32) -> [f32; 7] {
    let fixed = [52.0, 68.0, 132.0, 64.0, 28.0];
    let flex = (all - fixed.iter().sum::<f32>() - 6.0 * GAP - 26.0).max(150.0);
    let name = flex * 0.38;
    [
        fixed[0],
        name,
        flex - name,
        fixed[1],
        fixed[2],
        fixed[3],
        fixed[4],
    ]
}

fn cell(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(vec2(width, 28.0), layout, |ui| {
        ui.set_width(width);
        ui.spacing_mut().interact_size.x = width;
        ui.spacing_mut().combo_width = width;
        add(ui)
    })
    .inner
}

pub fn show(ui: &mut Ui, d: &mut ControllerProfile) {
    let count = i18n::format(
        "{n}/{max} LEDs",
        &[
            ("n", &d.leds.len().to_string()),
            ("max", &MAX_LEDS.to_string()),
        ],
    );
    if head(ui, &count, tr("Add LED"), d.leds.len() < MAX_LEDS) {
        let next = d.leds.iter().map(|l| l.index.saturating_add(1)).max();
        d.leds.push(LedMapping {
            index: next.unwrap_or(0),
            name: String::new(),
            mqtt_topic: String::new(),
            threshold: 0.01,
            color: LampColor::Red,
            button: None,
        });
    }
    if d.leds.is_empty() {
        return empty(ui, tr("No LEDs configured"));
    }
    let widths = widths(ui.available_width());
    ui.spacing_mut().item_spacing.x = GAP;
    let heads: Vec<Id> = ui
        .horizontal(|ui| {
            ui.add_space(6.0);
            let titles = [
                tr("Idx"),
                tr("Name"),
                tr("MQTT Topic"),
                tr("Threshold"),
                tr("Color"),
                tr("In button"),
            ];
            titles
                .iter()
                .zip(widths)
                .map(|(title, width)| {
                    cell(ui, width, |ui| {
                        note(ui, *title);
                        ui.response()
                    });
                    let id = ui.scope_id().with(("column", *title));
                    let at = ui.min_rect();
                    ui.interact(at, id, egui::Sense::hover())
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, *title));
                    id
                })
                .collect()
        })
        .inner;
    let mut removed = None;
    for (at, led) in d.leds.iter_mut().enumerate() {
        ui.push_id(at, |ui| {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    let [index, name, topic, threshold, color, button, trash] = widths;
                    cell(ui, index, |ui| {
                        number(ui, &mut led.index, 0..=byte(MAX_LEDS - 1), 0.1)
                    })
                    .labelled_by(heads[0]);
                    cell(ui, name, |ui| text(ui, &mut led.name, tr("LED name"), None))
                        .labelled_by(heads[1]);
                    let hint = example("physics_output_eu07/shp_state");
                    cell(ui, topic, |ui| text(ui, &mut led.mqtt_topic, &hint, None))
                        .labelled_by(heads[2]);
                    cell(ui, threshold, |ui| {
                        number(ui, &mut led.threshold, 0.0..=1.0, 0.01)
                    })
                    .labelled_by(heads[3]);
                    cell(ui, color, |ui| choose(ui, "color", &mut led.color, &COLORS))
                        .labelled_by(heads[4]);
                    let mut lit = led.button.map(f64::from);
                    cell(ui, button, |ui| optional(ui, &mut lit, "")).labelled_by(heads[5]);
                    // A button number is whole and below the count of the desk.
                    led.button = lit.map(|v| byte(index_of(v).min(MAX_BUTTONS - 1)));
                    cell(ui, trash, |ui| {
                        let name = i18n::format("Remove {name}", &[("name", &led.name)]);
                        let remove = remove_button(ui, &name);
                        if remove.clicked() {
                            removed = Some(at);
                        }
                        remove
                    });
                });
            });
        });
    }
    if let Some(at) = removed {
        d.leds.remove(at);
    }
}
