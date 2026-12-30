//! Live values of the levers, lamps and gauges, beside the whole desk.

use cab_bridge::models::Severity;
use cab_bridge_scene::{Light, Rgb, Side};
use cab_bridge_ui as kit;
use egui::{Color32, Sense, Stroke, Ui, vec2};

use crate::desk_buttons::name_of;
use crate::i18n::tr;
use crate::page::{Content, Cx};
use crate::readout::decimal;
use crate::twin::{self, Gauge};
use crate::widgets::side_name;
use cab_bridge_ui::note;

#[derive(Default)]
pub struct Telemetry;

/// The place of a lever from 0 to 1, None without a connected desk.
fn position(cx: &Cx<'_>, side: Side) -> Option<f32> {
    let lever = twin::lever(cx.v, side).filter(|_| twin::connected(cx.v))?;
    twin::position(cx.v, lever)
}

fn levers(ui: &mut Ui, cx: &Cx<'_>) {
    ui.columns(2, |columns| {
        for (side, ui) in Side::ALL.into_iter().zip(columns) {
            note(ui, side_name(side));
            let part = position(cx, side);
            let lever = twin::lever(cx.v, side).filter(|_| part.is_some());
            let value = lever.and_then(|lever| crate::levers::value(cx, lever));
            let value = value.unwrap_or_else(|| "—".to_owned());
            ui.label(kit::strong(value));
            kit::bar(ui, part.unwrap_or(0.0));
        }
    });
}

/// The gauges of the vehicle in the game.
fn gauges(ui: &mut Ui, gauges: &[Gauge]) {
    let p = kit::Palette::get();
    for gauge in gauges {
        let color = match gauge.severity {
            Severity::Normal => p.ink,
            Severity::Warning => p.warning,
            Severity::Critical => p.danger,
        };
        ui.add_space(12.0);
        kit::ends(
            ui,
            |ui| note(ui, &gauge.name),
            |ui| {
                let value = decimal(gauge.value.clone(), crate::i18n::language());
                ui.label(kit::strong(value).color(color))
            },
        );
        kit::bar(ui, gauge.part);
    }
}

/// The lamps that are on now, by name. The model beside shows where they are.
fn lamps(ui: &mut Ui, lights: &[Light]) {
    let count = format!("{} / {}", lights.len(), twin::RINGS.len());
    kit::ends(
        ui,
        |ui| kit::subtitle(ui, tr("Button lights")),
        |ui| ui.label(kit::strong(count)),
    );
    ui.add_space(4.0);
    if lights.is_empty() {
        return note(ui, tr("All off"));
    }
    for light in lights {
        ui.horizontal(|ui| {
            let Rgb { r, g, b } = light.color;
            let (place, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
            // On the dark cap of the desk, so a white lamp shows on a light panel too.
            let cap = kit::rgb(cab_bridge_brand::DARK.page);
            ui.painter().circle_filled(place.center(), 10.0, cap);
            let ring = Stroke::new(2.5, Color32::from_rgb(r, g, b));
            ui.painter().circle_stroke(place.center(), 5.5, ring);
            ui.label(name_of(light.button, true));
        });
    }
}

impl Content for Telemetry {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        levers(ui, cx);
        let dashboard = twin::dashboard_of(cx.v);
        gauges(ui, &dashboard.gauges);
        ui.add_space(20.0);
        lamps(ui, &dashboard.lights);
        ui.add_space(8.0);
        let from_desk = twin::live(cx.v).is_some_and(|l| l.lights.is_some());
        note(
            ui,
            tr(if from_desk {
                "Lamp commands from the desk"
            } else {
                "Lamp mapping from profile"
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable as _;

    use crate::lcd::Face;
    use crate::page::Page;
    use crate::testing::{Language, Window, picture, window};

    /// Sensors with a lamp command and a custom curve, and a fresh frame from the desk.
    fn feed(window: &mut Window) {
        let live = r#"{"revision":7,"lampSupply":true,"portMv":20000,"lampVolts":true,"playing":false,"customMask":1,"lights":"8000000000000000",
            "levers":[{"raw":8192,"status":1,"temperature":35,"motor":3},{"raw":0,"status":1,"temperature":35,"motor":3}]}"#;
        window.state().link.change(|v| {
            v.live = serde_json::from_str(live).ok();
            v.hear_a_frame();
        });
        window.run();
    }

    #[test]
    fn it_shows_the_levers_and_the_lamps() {
        for (language, theme) in [(Language::English, "light"), (Language::Polish, "dark")] {
            let mut window = window(language, Page::Desk);
            let name = |en: &'static str| {
                let _language = cab_bridge_ui::text::scope(language.id());
                crate::i18n::tr(en).to_owned()
            };
            if theme == "dark" {
                window.get_by_label("Ciemny").click();
                window.run();
            }
            feed(&mut window);
            window.get_by_label("1 / 18");
            window.get_by_label(&name("Lamp commands from the desk"));
            picture(&mut window, &format!("twin-{theme}"));
            assert!(matches!(
                window.state().desk.lcd().map(|l| &l.face),
                Some(Face::Vehicle(_))
            ));
        }
    }
}
