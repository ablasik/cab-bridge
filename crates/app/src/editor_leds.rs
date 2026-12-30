//! The lamps of a profile, one row for each.

use crate::i18n::Value;
use crate::number::{byte, index as index_of};
use cab_bridge::models::{ControllerProfile, LampColor, LedMapping, MAX_BUTTONS};
use cab_bridge_ui::Choice;
use egui::{Id, Response, Ui, vec2};

use super::fields::{example, free_index};
use crate::i18n::{self, tr};
use cab_bridge_ui::form::{choose, empty, head, number, optional, remove_button, text};
use cab_bridge_ui::note;

/// `MAX_LEDS` in crates/bridge/src/profile/validator.rs.
const MAX_LEDS: usize = 24;
const COLORS: [Choice<LampColor>; 6] = [
    Choice::new(LampColor::Red, /* tr */ "red"),
    Choice::new(LampColor::Orange, /* tr */ "orange"),
    Choice::new(LampColor::Yellow, /* tr */ "yellow"),
    Choice::new(LampColor::Green, /* tr */ "green"),
    Choice::new(LampColor::Blue, /* tr */ "blue"),
    Choice::new(LampColor::White, /* tr */ "white"),
];
const GAP: f32 = 8.0;

/// Index, name, topic, threshold, colour, button, remove.
fn widths(all: f32) -> [f32; 7] {
    let fixed = [72.0, 72.0, 132.0, 72.0, 28.0];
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
    ui.allocate_ui_with_layout(vec2(width, 36.0), layout, |ui| {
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
            Value::new("n", &d.leds.len().to_string()),
            Value::new("max", &MAX_LEDS.to_string()),
        ],
    );
    if head(ui, &count, tr("Add LED"), d.leds.len() < MAX_LEDS) {
        let index = free_index(d.leds.iter().map(|l| l.index));
        d.leds.push(LedMapping {
            index,
            name: String::new(),
            mqtt_topic: String::new(),
            role: None,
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
    let heads = column_heads(ui, widths);
    let mut removed = None;
    for (at, led) in d.leds.iter_mut().enumerate() {
        ui.push_id(at, |ui| {
            if led_row(ui, led, heads, widths) {
                removed = Some(at);
            }
        });
    }
    if let Some(at) = removed {
        d.leds.remove(at);
    }
}

/// One LED. True when it is to be removed.
fn led_row(ui: &mut Ui, led: &mut LedMapping, heads: [Id; 6], widths: [f32; 7]) -> bool {
    let mut removed = false;
    let [
        index_head,
        name_head,
        topic_head,
        threshold_head,
        color_head,
        button_head,
    ] = heads;
    cab_bridge_ui::frame(ui, |ui| {
        ui.horizontal(|ui| {
            let [index, name, topic, threshold, color, button, trash] = widths;
            cell(ui, index, |ui| {
                number(ui, &mut led.index, 0..=byte(MAX_LEDS - 1), 0.1)
            })
            .labelled_by(index_head);
            cell(ui, name, |ui| text(ui, &mut led.name, tr("LED name"), None))
                .labelled_by(name_head);
            let hint = example("physics_output_eu07/shp_state");
            let topic = cell(ui, topic, |ui| text(ui, &mut led.mqtt_topic, &hint, None))
                .labelled_by(topic_head);
            if topic.changed() {
                led.role = None;
            }
            cell(ui, threshold, |ui| {
                number(ui, &mut led.threshold, 0.0..=1.0, 0.01)
            })
            .labelled_by(threshold_head);
            cell(ui, color, |ui| choose(ui, "color", &mut led.color, &COLORS))
                .labelled_by(color_head);
            let mut lit = led.button.map(f64::from);
            cell(ui, button, |ui| optional(ui, &mut lit, "")).labelled_by(button_head);
            // A button number is whole and below the count of the desk.
            led.button = lit.map(|v| byte(index_of(v).min(MAX_BUTTONS - 1)));
            cell(ui, trash, |ui| {
                let name = i18n::format("Remove {name}", &[Value::new("name", &led.name)]);
                let remove = remove_button(ui, &name);
                removed = remove.clicked();
                remove
            });
        });
    });
    removed
}

/// The titles of the columns. Their ids name the fields below them.
fn column_heads(ui: &mut Ui, widths: [f32; 7]) -> [Id; 6] {
    let [index, name, topic, threshold, color, button, _] = widths;
    let titles = [
        (tr("Idx"), index),
        (tr("Name"), name),
        (tr("MQTT Topic"), topic),
        (tr("Threshold"), threshold),
        (tr("Color"), color),
        (tr("In button"), button),
    ];
    ui.horizontal(|ui| {
        ui.add_space(cab_bridge_ui::PADDING);
        titles.map(|(title, width)| {
            cell(ui, width, |ui| {
                note(ui, title);
                ui.response()
            });
            let id = ui.scope_id().with(("column", title));
            let at = ui.min_rect();
            ui.interact(at, id, egui::Sense::hover())
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, title));
            id
        })
    })
    .inner
}
