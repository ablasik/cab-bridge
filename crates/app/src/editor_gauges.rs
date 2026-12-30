//! The gauges of a profile with their zones.

use crate::i18n::Value;
use cab_bridge::models::{ControllerProfile, DashboardGauge, GaugeZone, Severity};
use cab_bridge_ui as kit;
use cab_bridge_ui::Choice;
use egui::Ui;

use super::fields::{after_removal, example};
use crate::i18n::{self, tr};
use cab_bridge_ui::form::{
    Entry, any_number, choose, empty, entry, head, number, remove_button, text_row,
};
use cab_bridge_ui::note;

const SEVERITIES: [Choice<Severity>; 3] = [
    Choice::new(Severity::Normal, /* tr */ "normal"),
    Choice::new(Severity::Warning, /* tr */ "warning"),
    Choice::new(Severity::Critical, /* tr */ "critical"),
];

pub fn show(ui: &mut Ui, d: &mut ControllerProfile, open: &mut Option<usize>) {
    let count = i18n::format(
        "{n} gauges",
        &[Value::new("n", &d.gauges.len().to_string())],
    );
    if head(ui, &count, tr("Add Gauge"), true) {
        d.gauges.push(DashboardGauge {
            name: String::new(),
            mqtt_topic: String::new(),
            unit: String::new(),
            min: 0.0,
            max: 100.0,
            decimals: 0,
            zones: Vec::new(),
        });
    }
    let mut removed = None;
    for (at, gauge) in d.gauges.iter_mut().enumerate() {
        ui.push_id(at, |ui| {
            cab_bridge_ui::frame(ui, |ui| {
                let range = format!("{}–{} {}", gauge.min, gauge.max, gauge.unit);
                let zones = i18n::format(
                    "Zones: {n}",
                    &[Value::new("n", &gauge.zones.len().to_string())],
                );
                if entry(
                    ui,
                    open,
                    &Entry {
                        at,
                        index: None,
                        name: &gauge.name,
                        details: &[range, zones],
                    },
                ) {
                    removed = Some(at);
                }
                if *open == Some(at) {
                    fields(ui, gauge);
                }
            });
        });
    }
    if let Some(at) = removed {
        d.gauges.remove(at);
        *open = after_removal(*open, at);
    }
    if d.gauges.is_empty() {
        empty(ui, tr("No gauges configured"));
    }
}

fn fields(ui: &mut Ui, gauge: &mut DashboardGauge) {
    cab_bridge_ui::line(ui);
    ui.columns_const(|[left, right]| {
        {
            let ui = &mut *left;
            text_row(ui, tr("Name"), &mut gauge.name, "");
        }
        {
            let ui = &mut *right;
            let hint = example("physics_output_eu07/hasler_speed");
            text_row(ui, tr("MQTT Topic"), &mut gauge.mqtt_topic, &hint);
        }
        {
            let ui = &mut *left;
            text_row(ui, tr("Unit"), &mut gauge.unit, "km/h");
        }
        {
            let ui = &mut *right;
            kit::row(ui, tr("Decimals"), |ui| {
                number(ui, &mut gauge.decimals, 0..=4, 0.05);
            });
        }
        {
            let ui = &mut *left;
            kit::row(ui, tr("Min"), |ui| any_number(ui, &mut gauge.min));
        }
        {
            let ui = &mut *right;
            kit::row(ui, tr("Max"), |ui| any_number(ui, &mut gauge.max));
        }
    });
    ui.add_space(8.0);
    if head(ui, tr("Zones"), tr("Add Zone"), true) {
        gauge.zones.push(GaugeZone {
            hi: gauge.max,
            severity: Severity::Normal,
        });
    }
    let mut removed = None;
    for (at, zone) in gauge.zones.iter_mut().enumerate() {
        ui.push_id(("zone", at), |ui| {
            ui.horizontal(|ui| {
                note(ui, "≤");
                any_number(ui, &mut zone.hi).widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::SpinButton, true, tr("Max"))
                });
                ui.allocate_ui(egui::vec2(150.0, 28.0), |ui| {
                    ui.set_width(150.0);
                    ui.spacing_mut().combo_width = 150.0;
                    choose(ui, "severity", &mut zone.severity, &SEVERITIES).widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr("Zones"))
                    });
                });
                let name = i18n::format(
                    "Remove {name}",
                    &[Value::new("name", &format!("≤ {}", zone.hi))],
                );
                if remove_button(ui, &name).clicked() {
                    removed = Some(at);
                }
            });
        });
    }
    if let Some(at) = removed {
        gauge.zones.remove(at);
    }
}
