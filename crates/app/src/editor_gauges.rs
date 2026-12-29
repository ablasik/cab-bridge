//! The gauges of a profile with their zones.

use dragon_bridge::models::{ControllerProfile, DashboardGauge, GaugeZone};
use dragon_bridge_ui as kit;
use egui::Ui;
use egui_lucide::Lucide;

use super::fields::*;
use crate::i18n::{self, tr};
use crate::widgets::note;

const SEVERITIES: [(&str, &str); 3] = [
    ("normal", /* tr */ "normal"),
    ("warning", /* tr */ "warning"),
    ("critical", /* tr */ "critical"),
];

pub fn show(ui: &mut Ui, d: &mut ControllerProfile, open: &mut Option<usize>) {
    let count = i18n::format("{n} gauges", &[("n", &d.gauges.len().to_string())]);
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
            card(ui, |ui| {
                let range = format!("{}–{} {}", gauge.min, gauge.max, gauge.unit);
                let zones = i18n::format("Zones: {n}", &[("n", &gauge.zones.len().to_string())]);
                if entry(ui, open, at, None, &gauge.name, &[range, zones]) {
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
        if *open == Some(at) {
            *open = None;
        }
    }
    if d.gauges.is_empty() {
        empty(ui, tr("No gauges configured"));
    }
}

fn fields(ui: &mut Ui, gauge: &mut DashboardGauge) {
    ui.separator();
    ui.columns(2, |c| {
        {
            let ui = &mut c[0];
            text_row(ui, tr("Name"), &mut gauge.name, "");
        }
        {
            let ui = &mut c[1];
            let hint = example("physics_output_eu07/hasler_speed");
            text_row(ui, tr("MQTT Topic"), &mut gauge.mqtt_topic, &hint);
        }
        {
            let ui = &mut c[0];
            text_row(ui, tr("Unit"), &mut gauge.unit, "km/h");
        }
        {
            let ui = &mut c[1];
            kit::row(ui, tr("Decimals"), |ui| {
                number(ui, &mut gauge.decimals, 0..=4, 0.05);
            });
        }
        {
            let ui = &mut c[0];
            kit::row(ui, tr("Min"), |ui| any_number(ui, &mut gauge.min));
        }
        {
            let ui = &mut c[1];
            kit::row(ui, tr("Max"), |ui| any_number(ui, &mut gauge.max));
        }
    });
    ui.add_space(8.0);
    if head(ui, tr("Zones"), tr("Add Zone"), true) {
        gauge.zones.push(GaugeZone {
            hi: gauge.max,
            severity: "normal".into(),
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
                let name = i18n::format("Remove {name}", &[("name", &format!("≤ {}", zone.hi))]);
                if icon_button(ui, Lucide::Trash, &name, true).clicked() {
                    removed = Some(at);
                }
            });
        });
    }
    if let Some(at) = removed {
        gauge.zones.remove(at);
    }
}
