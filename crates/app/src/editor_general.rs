//! The first tab of the editor: what the vehicle is called.

use cab_bridge::models::ControllerProfile;
use cab_bridge_ui as kit;
use egui::Ui;

use crate::i18n::tr;
use cab_bridge_ui::form::{pick, text, text_row};
use cab_bridge_ui::note;

struct Preset {
    name: &'static str,
    /// Its sketch.
    picture: &'static str,
}

const fn preset(name: &'static str, picture: &'static str) -> Preset {
    Preset { name, picture }
}

const LOCOMOTIVES: [Preset; 11] = [
    preset("EU07 / EP07", "eu07"),
    preset("EP08", "ep08"),
    preset("ČD 163", "cd163"),
    preset("ET22", "et22"),
    preset("ET25 Dragon 2", "dragon"),
    preset("E186 Traxx", "traxx"),
    preset("BR 285 Traxx", "br285"),
    preset("ED250 Pendolino", "ed250"),
    preset("EN57 / EN71", "en57"),
    preset("EN76 / EN96 Elf", "elf"),
    preset("36WEd Impuls 2", "impuls"),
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
                pick(
                    ui,
                    "locomotive",
                    tr("Presets"),
                    &LOCOMOTIVES.map(|l| l.name),
                )
            })
            .inner
        };
        let field = |ui: &mut Ui| {
            text(ui, &mut d.locomotive, tr("e.g. EU07"), None);
        };
        let chosen = kit::beside(ui, ends, field);
        if let Some(preset) = chosen.and_then(|i| LOCOMOTIVES.get(i)) {
            d.locomotive = preset.name.into();
            d.picture = Some(preset.picture.into());
        }
    });
    kit::row(ui, tr("Version"), |ui| note(ui, &d.version));
}

#[cfg(test)]
mod tests {
    use super::LOCOMOTIVES;

    #[test]
    fn every_preset_has_its_sketch() {
        for preset in LOCOMOTIVES {
            assert!(
                crate::sketch::exists(Some(preset.picture)),
                "{}",
                preset.name
            );
        }
    }
}
