//! Live values of the levers, lamps and gauges, with the quick haptics and checks of the desk in tabs.

use dragon_bridge::state::Bridge;
use dragon_bridge_scene::{Light, Rgb, Side};
use dragon_bridge_ui::Choice;
use dragon_bridge_ui::{self as kit, Palette};
use egui::{Color32, Sense, Stroke, Ui, vec2};

use crate::controller::{Lever, Source};
use crate::i18n::tr;
use crate::lcd::{Lcd, Monitor};
use crate::lever::TRAVEL;
use crate::levers_haptics::{Tuned, Tuning};
use crate::live::Link;
use crate::page::{Content, Cx};
use crate::service::Panel;
use crate::twin;
use crate::widgets::{self, heading, note, side_name};

/// What a draft of the haptics belongs to.
#[derive(Clone, Copy, Default, PartialEq)]
struct Subject {
    side: Side,
    lever: Option<usize>,
    source: Option<Source>,
}

/// The force of either lever, as on its own page.
#[derive(Default)]
struct Haptics {
    side: Side,
    of: Subject,
    tuning: Tuning,
}

impl Haptics {
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let sides = Side::ALL.map(|side| Choice::new(side, side_name(side)));
        // Its own id, or the segments collide with the tabs above.
        ui.push_id("side", |ui| kit::segmented(ui, &mut self.side, &sides));
        let side = self.side;
        let lever = twin::lever(cx.v, side);
        let source = stored(cx, lever).map(|l| l.source);
        let of = Subject {
            side,
            lever,
            source,
        };
        if self.of != of {
            self.of = of;
            self.tuning.reset();
        }
        let index = lever.unwrap_or_else(|| side.index());
        let shown = Tuned {
            side,
            index,
            // Without the lever on the desk this is a preview.
            live: twin::live(cx.v).filter(|_| lever.is_some()),
            angle: position(cx, side).map_or(0.0, |part| -angle(cx, side, part)),
        };
        if self.tuning.show(ui, cx, &shown) {
            cx.nav.calibrate(index);
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Tab {
    #[default]
    Values,
    Haptics,
    Service,
}

#[derive(Default)]
pub struct Telemetry {
    tab: Tab,
    monitor: Monitor,
    haptics: Haptics,
    service: Panel,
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
    let p = Palette::get();
    ui.columns(2, |columns| {
        for (side, ui) in Side::ALL.into_iter().zip(columns) {
            ui.label(egui::RichText::new(side_name(side)).size(12.0).color(p.dim));
            let part = position(cx, side);
            let value = part.map_or_else(
                || "—".to_owned(),
                |part| format!("{:.1}° · {:.0}%", angle(cx, side, part), part * 100.0),
            );
            ui.label(egui::RichText::new(value).font(heading(14.0)).color(p.ink));
            widgets::bar(ui, part.unwrap_or(0.0));
        }
    });
}

fn lamps(ui: &mut Ui, cx: &Cx<'_>, lights: &[Light]) {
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
    let connected = twin::connected(cx.v);
    let pressed = if connected {
        twin::pressed(cx.v)
    } else {
        Vec::new()
    };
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
            let border = match lights.iter().find(|l| l.button == *n) {
                Some(light) => {
                    let Rgb { r, g, b } = light.color;
                    let color = Color32::from_rgb(r, g, b);
                    let glow = Color32::from_rgba_unmultiplied(r, g, b, 70);
                    ui.painter().circle_filled(centre, 16.0, glow);
                    color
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
        let tabs = [
            Choice::new(Tab::Values, tr("Telemetry")),
            Choice::new(Tab::Haptics, tr("Haptics")),
            Choice::new(Tab::Service, tr("Service")),
        ];
        if kit::segmented(ui, &mut self.tab, &tabs) {
            // A tab starts afresh, like a new page.
            self.haptics = Haptics::default();
            self.service.leave(cx.link);
            self.service.reset();
        }
        ui.add_space(14.0);
        match self.tab {
            Tab::Values => {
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
            Tab::Haptics => self.haptics.show(ui, cx),
            Tab::Service => self.service.show(ui, cx),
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
    fn the_tabs_show_the_levers_lamps_and_checks() {
        for (language, theme) in [(Language::English, "light"), (Language::Polish, "dark")] {
            let mut window = window(language, Page::Telemetry);
            let name = |en: &'static str| {
                let _language = dragon_bridge_ui::text::scope(language.id());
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
        let mut window = window(Language::English, Page::Telemetry);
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
