//! Live values of the levers, lamps and gauges, beside the whole desk.

use cab_bridge_scene::{Light, Rgb, Side};
use cab_bridge_ui as kit;
use egui::{Color32, Sense, Stroke, Ui, vec2};

use crate::controller::Lever;
use crate::i18n::tr;
use crate::lcd::{Lcd, Monitor};
use crate::lever::TRAVEL;
use crate::page::{Content, Cx};
use crate::twin;
use crate::widgets::side_name;
use cab_bridge_ui::note;

#[derive(Default)]
pub struct Telemetry {
    monitor: Monitor,
}

fn stored<'a>(cx: &Cx<'a>, lever: Option<usize>) -> Option<&'a Lever> {
    cx.v.config.as_ref()?.levers.get(lever?)
}

/// The angle of a lever as the list shows it, positive away from the middle towards full.
fn angle(cx: &Cx<'_>, side: Side, part: f32) -> f32 {
    let lever = stored(cx, twin::lever(cx.v, side));
    let brake = lever.map_or(side == Side::Brake, |l| l.brake);
    let way = if brake { -1.0 } else { 1.0 };
    way * (part - 0.5) * TRAVEL
}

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
            let value = part.map_or_else(
                || "—".to_owned(),
                |part| {
                    let angle = crate::number::degrees(angle(cx, side, part).into());
                    format!("{angle} · {}", kit::percent(part))
                },
            );
            ui.label(kit::strong(value));
            kit::bar(ui, part.unwrap_or(0.0));
        }
    });
}

/// The height of a row of lamps with their numbers.
const ROW: f32 = 46.0;

fn lamps(ui: &mut Ui, cx: &Cx<'_>, lights: &[Light]) {
    // The desk is dark whatever the theme of the window is, like the picture of its screen above.
    let p = cab_bridge_brand::DARK;
    let count = format!("{} / {}", lights.len(), twin::RINGS.len());
    kit::ends(
        ui,
        |ui| kit::subtitle(ui, tr("Button lights")),
        |ui| ui.label(kit::strong(count)),
    );
    ui.add_space(4.0);
    let connected = twin::connected(cx.v);
    let pressed = if connected {
        twin::pressed(cx.v)
    } else {
        Vec::new()
    };
    let size = vec2(ui.available_width(), 3.0 * ROW + 2.0 * kit::PADDING);
    let (field, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(field, kit::FRAME, kit::rgb(p.page));
    let inside = field.shrink(kit::PADDING);
    let width = inside.width() / 6.0;
    for (line, rings) in twin::RINGS.chunks(6).enumerate() {
        let row = inside.min + vec2(0.0, line as f32 * ROW);
        for (i, n) in rings.iter().enumerate() {
            let centre = row + vec2(width * (i as f32 + 0.5), 14.0);
            let light = lights.iter().find(|l| l.button == *n);
            let fill = if pressed.contains(n) {
                kit::rgb(p.primary)
            } else {
                kit::rgb(p.hover)
            };
            let border = match light {
                Some(light) => {
                    let Rgb { r, g, b } = light.color;
                    let color = Color32::from_rgb(r, g, b);
                    let glow = Color32::from_rgba_unmultiplied(r, g, b, 70);
                    ui.painter().circle_filled(centre, 16.0, glow);
                    color
                }
                None => kit::rgb(p.line),
            };
            let stroke = Stroke::new(3.0, border);
            ui.painter().circle(centre, 10.5, fill, stroke);
            ui.painter().text(
                centre + vec2(0.0, 22.0),
                egui::Align2::CENTER_CENTER,
                n,
                egui::FontId::proportional(cab_bridge_ui::size::SMALL),
                kit::rgb(p.ink),
            );
        }
    }
}

impl Content for Telemetry {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        levers(ui, cx);
        ui.add_space(12.0);
        let width = ui.available_width();
        self.monitor.show(ui, Lcd::driving(cx.v), width);
        ui.add_space(16.0);
        lamps(ui, cx, &twin::dashboard_of(cx.v).lights);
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
                Some(Face::Driving(_))
            ));
        }
    }
}
