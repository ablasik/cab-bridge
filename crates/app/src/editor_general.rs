//! The first tab of the editor: what the vehicle is called.

use dragon_bridge::models::ControllerProfile;
use dragon_bridge_ui as kit;
use egui::Ui;

use super::fields::{pick, text, text_row};
use crate::i18n::tr;
use crate::widgets::note;

const LOCOMOTIVES: [&str; 11] = [
    "EU07 / EP07",
    "EP08",
    "ČD 163",
    "ET22",
    "ET25 Dragon 2",
    "E186 Traxx",
    "BR 285 Traxx",
    "ED250 Pendolino",
    "EN57 / EN71",
    "EN76 / EN96 Elf",
    "36WEd Impuls 2",
];

pub fn show(ui: &mut Ui, d: &mut ControllerProfile) {
    ui.set_max_width(560.0);

    text_row(ui, tr("Name"), &mut d.name, tr("e.g. EU07 Basic"));
    text_row(
        ui,
        tr("Description"),
        &mut d.description,
        tr("Brief description"),
    );
    kit::row(ui, tr("Locomotive"), |ui| {
        ui.horizontal_centered(|ui| {
            let width = (ui.available_width() - 150.0).max(100.0);
            let layout = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(egui::vec2(width, 28.0), layout, |ui| {
                text(ui, &mut d.locomotive, tr("e.g. EU07"), None);
            });
            let chosen = pick(ui, "locomotive", tr("Presets"), &LOCOMOTIVES);
            if let Some(&name) = chosen.and_then(|i| LOCOMOTIVES.get(i)) {
                d.locomotive = name.into();
            }
        });
    });
    kit::row(ui, tr("Version"), |ui| note(ui, &d.version));
}
