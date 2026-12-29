//! Live values of the levers, lamps and gauges, with the quick haptics and checks of the desk in tabs.

use dragon_bridge::state::Bridge;
use egui::{Color32, Sense, Stroke, Ui, vec2};

use crate::i18n::tr;
use crate::lcd::{Lcd, Monitor};
use crate::levers_haptics::Tuning;
use crate::live::Link;
use crate::page::{Content, Cx};
use crate::service::Panel;
use crate::twin;
use crate::widgets::{self, heading, note};
use dragon_bridge_ui::Palette;

/// The force of either lever, as on its own page.
#[derive(Default)]
struct Haptics {
    side: usize,
    /// The lever that the draft belongs to.
    of: (usize, Option<usize>, Option<u8>),
    tuning: Tuning,
}

impl Haptics {
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let names = [side_name(0), side_name(1)];
        // Its own id, or the segments collide with the tabs above.
        ui.push_id("side", |ui| widgets::tabs(ui, &mut self.side, &names));
        let side = self.side;
        let lever = twin::levers(cx.v)[side];
        let stored = lever.and_then(|i| cx.v.config.as_ref()?.levers.get(i));
        let of = (side, lever, stored.map(|l| l.source));
        if self.of != of {
            self.of = of;
            self.tuning.reset();
        }
        let part = positions(cx)[side];
        let angle = part.map_or(0.0, |part| -angle(cx, side, lever, part));
        // Without the lever on the desk this is a preview.
        let live = twin::live(cx.v).filter(|_| lever.is_some());
        let index = lever.unwrap_or(side);
        if self.tuning.show(ui, cx, side, index, live, angle) {
            cx.nav.open_lever(index, true);
        }
    }
}

#[derive(Default)]
pub struct Telemetry {
    tab: usize,
    monitor: Monitor,
    haptics: Haptics,
    service: Panel,
}

/// The angle of a lever as the list shows it, positive away from the middle towards full.
pub fn angle(cx: &Cx<'_>, slot: usize, lever: Option<usize>, part: f32) -> f32 {
    let stored = lever.and_then(|i| cx.v.config.as_ref()?.levers.get(i));
    let way = if stored.map_or(slot == 1, |l| l.brake) {
        -1.0
    } else {
        1.0
    };
    way * (part - 0.5) * 88.6
}

/// The place of both levers from 0 to 1, None without a connected desk.
pub fn positions(cx: &Cx<'_>) -> [Option<f32>; 2] {
    let connected = twin::connected(cx.v);
    twin::levers(cx.v).map(|i| twin::position(cx.v, i?).filter(|_| connected))
}

/// The pressed buttons with a lamp.
pub fn pressed(cx: &Cx<'_>) -> Vec<u8> {
    let connected = twin::connected(cx.v);
    twin::RINGS
        .into_iter()
        .filter(|n| connected && cx.v.controller.is_button_pressed(*n))
        .collect()
}

pub fn side_name(slot: usize) -> &'static str {
    if slot == 0 {
        tr("Left lever")
    } else {
        tr("Right lever")
    }
}

fn levers(ui: &mut Ui, cx: &Cx<'_>) {
    let p = Palette::get();
    let all = twin::levers(cx.v);
    let parts = positions(cx);
    ui.columns(2, |columns| {
        for (slot, ui) in columns.iter_mut().enumerate() {
            ui.label(egui::RichText::new(side_name(slot)).size(12.0).color(p.dim));
            let value = parts[slot].map_or("—".to_owned(), |part| {
                let angle = angle(cx, slot, all[slot], part);
                format!("{angle:.1}° · {:.0}%", part * 100.0)
            });
            ui.label(egui::RichText::new(value).font(heading(14.0)).color(p.ink));
            widgets::bar(ui, parts[slot].unwrap_or(0.0));
        }
    });
}

fn lamps(ui: &mut Ui, cx: &Cx<'_>, lights: &[(u8, u32)]) {
    let p = Palette::get();
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(tr("Button lights"))
                .font(heading(14.0))
                .color(p.ink),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let count = format!("{} / {}", lights.len(), twin::RINGS.len());
            ui.label(egui::RichText::new(count).color(p.ink));
        });
    });
    let pressed = pressed(cx);
    let width = ui.available_width() / 6.0;
    for rings in twin::RINGS.chunks(6) {
        let (row, _) = ui.allocate_exact_size(vec2(width * 6.0, 46.0), Sense::hover());
        for (i, n) in rings.iter().enumerate() {
            let centre = row.left_top() + vec2(width * (i as f32 + 0.5), 14.0);
            let fill = if pressed.contains(n) {
                p.primary
            } else {
                p.hover
            };
            let border = match lights.iter().find(|(l, _)| l == n) {
                Some((_, color)) => {
                    let [_, r, g, b] = color.to_be_bytes();
                    let glow = Color32::from_rgba_unmultiplied(r, g, b, 70);
                    ui.painter().circle_filled(centre, 16.0, glow);
                    Color32::from_rgb(r, g, b)
                }
                None => p.line,
            };
            let stroke = Stroke::new(3.0, border);
            ui.painter().circle(centre, 10.5, fill, stroke);
            ui.painter().text(
                centre + vec2(0.0, 22.0),
                egui::Align2::CENTER_CENTER,
                n,
                egui::FontId::proportional(12.0),
                p.ink,
            );
        }
    }
}

impl Content for Telemetry {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        levers(ui, cx);
        ui.add_space(10.0);
        let labels = [tr("Telemetry"), tr("Haptics"), tr("Service")];
        if widgets::tabs(ui, &mut self.tab, &labels) {
            // A tab starts afresh, like a new page.
            self.haptics = Haptics::default();
            self.service.leave(cx.link);
            self.service.reset();
        }
        ui.add_space(14.0);
        match self.tab {
            0 => {
                let width = ui.available_width();
                self.monitor.show(ui, Lcd::driving(cx.v), width);
                ui.add_space(14.0);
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
            1 => self.haptics.show(ui, cx),
            _ => self.service.show(ui, cx),
        }
    }

    fn open(&mut self, _cx: &mut Cx<'_>) {
        *self = Self::default();
    }

    fn leave(&mut self, link: &Link) {
        self.service.leave(link);
    }

    fn quit(&mut self, bridge: &Bridge) {
        self.service.quit(bridge);
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable as _;

    use crate::lcd::Face;
    use crate::page::Page;
    use crate::testing::{Window, picture, window};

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
    fn the_tabs_show_the_levers_lamps_and_checks() {
        for (language, theme) in [("en", "light"), ("pl", "dark")] {
            let mut window = window(language, Page::Telemetry);
            let name = |en: &'static str| {
                let _language = dragon_bridge_ui::text::scope(language);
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
            window
                .get_all_by_label(&name("Haptics"))
                .last()
                .unwrap()
                .click();
            window.run();
            feed(&mut window);
            picture(&mut window, &format!("twin-haptics-{theme}"));
            window
                .get_all_by_label(&name("Service"))
                .last()
                .unwrap()
                .click();
            window.run();
            feed(&mut window);
            window
                .get_by_label(&name("Record travel and buttons"))
                .click();
            window.run();
            feed(&mut window);
            picture(&mut window, &format!("twin-service-{theme}"));
            window.get_by_label(&name("Stop recording"));
        }
    }

    #[test]
    fn the_force_curve_editor_opens_from_the_haptics() {
        let mut window = window("en", Page::Telemetry);
        window.get_by_label("Haptics").click();
        window.run();
        feed(&mut window);
        window.get_by_label("Edit force curve").click();
        window.run();
        assert_eq!(window.state().nav.page, Page::Haptics);
        assert_eq!(window.state().nav.curve.origin, Page::Telemetry);
        assert_eq!(window.state().nav.curve.feel, 1);
    }
}
