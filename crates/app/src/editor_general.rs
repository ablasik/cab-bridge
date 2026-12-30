//! The first tab of the editor: what the vehicle is called.

use cab_bridge::models::ControllerProfile;
use cab_bridge_ui as kit;
use egui::Ui;

use crate::i18n::tr;
use cab_bridge_ui::form::{pick, text, text_row};
use cab_bridge_ui::note;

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
        let ends = |ui: &mut Ui| {
            ui.allocate_ui(egui::vec2(140.0, 36.0), |ui| {
                pick(ui, "locomotive", tr("Presets"), &LOCOMOTIVES)
            })
            .inner
        };
        let field = |ui: &mut Ui| {
            text(ui, &mut d.locomotive, tr("e.g. EU07"), None);
        };
        let chosen = kit::beside(ui, ends, field);
        if let Some(&name) = chosen.and_then(|i| LOCOMOTIVES.get(i)) {
            d.locomotive = name.into();
        }
    });
    kit::row(ui, tr("Version"), |ui| note(ui, &d.version));
}
