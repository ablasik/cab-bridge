//! Tests and diagnosis of the desk.

mod diagnostics;
mod history;
mod tests_panel;

pub use tests_panel::Panel;

use crate::i18n::Value;
use dragon_bridge::serial::wifi;
use dragon_bridge::state::Bridge;
use dragon_bridge_scene::Side;
use dragon_bridge_ui as kit;
use dragon_bridge_ui::Choice;
use egui::{RichText, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use egui_lucide::Lucide;

use crate::i18n::{self, tr};
use crate::live::{Link, View};
use crate::page::{Content, Cx, Page};
use crate::twin;
use crate::widgets::{Panels, heading, icon, jump, note, side_name, split_panel};
use dragon_bridge_ui::Palette;

/// The margin the window leaves round a page.
const MARGIN: f32 = 28.0;

#[derive(Default)]
pub struct Service {
    tab: Tab,
    panel: Panel,
    diagnostics: diagnostics::Diagnostics,
    history: history::History,
}

/// The right side of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Tests,
    Diagnostics,
}

impl Service {
    fn list(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let p = Palette::get();
        ui.label(
            RichText::new(tr("Service"))
                .font(heading(32.0))
                .color(p.ink),
        );
        ui.add_space(6.0);
        note(
            ui,
            tr("Connect the desk and close the game before testing."),
        );
        ui.add_space(14.0);
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter()
            .hline(line.x_range(), line.center().y, Stroke::new(1.0, p.line));

        let v = cx.v;
        let detail = tr(if v.port.is_some() {
            "Desk connected"
        } else {
            "Desk not connected"
        });
        if jump(ui, Lucide::Cable, tr("Connection"), Some(detail), None).clicked() {
            cx.nav.go(Page::Settings);
        }
        controller_row(ui, v);
        let supply = tr(match twin::live(v) {
            None => "No desk frames",
            Some(l) if l.supply_fault() => "Fault detected",
            Some(l) if l.lamp_supply => "Ready",
            Some(_) => "No power",
        });
        if jump(ui, Lucide::Power, tr("Power supply"), Some(supply), None).clicked() {
            cx.nav.go(Page::Settings);
        }
        for side in Side::ALL {
            let Some(lever) = twin::lever(v, side) else {
                continue;
            };
            let detail = Some(tr("Calibration"));
            if jump(ui, Lucide::Joystick, side_name(side), detail, None).clicked() {
                cx.nav.calibrate(lever);
            }
        }
        if jump(ui, Lucide::Activity, tr("Telemetry"), None, None).clicked() {
            cx.nav.go(Page::Telemetry);
        }
        if jump(ui, Lucide::FileText, tr("Log"), None, None).clicked() {
            cx.nav.log_open = true;
        }
        self.history.show(ui, twin::live(v));
    }
}

/// Wiring, Wi-Fi and updates restart the controller, so they stay on its own page.
fn controller_row(ui: &mut Ui, v: &View) {
    let p = Palette::get();
    let config = v.config.as_ref().filter(|_| v.port.is_some());
    let mut hint = config.map_or_else(String::new, |config| {
        let firmware = i18n::format(
            "firmware {version}",
            &[Value::new("version", &config.version)],
        );
        format!("{}, {firmware}. ", config.board)
    });
    hint += tr("Opens the page of the desk in your browser.");
    if v.wireless() {
        hint += " ";
        hint += tr(
            "It asks for a name and a password: dragonbridge, and what the desk shows on its page Status.",
        );
    }
    let row = ui.horizontal(|ui| {
        ui.set_min_height(72.0);
        let (at, _) = ui.allocate_exact_size(vec2(39.0, 24.0), Sense::hover());
        icon(
            ui,
            Lucide::Cpu,
            pos2(at.left() + 25.0, at.center().y),
            18.0,
            p.dim,
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(16.0);
            let open = ui
                .add_enabled_ui(v.port.is_some(), |ui| {
                    kit::button(ui, tr("Open"), kit::Button::Normal)
                })
                .inner;
            if open.clicked() {
                let host = if v.wireless() {
                    wifi::HOST
                } else {
                    "192.168.7.1"
                };
                ui.ctx()
                    .open_url(egui::OpenUrl::new_tab(format!("http://{host}")));
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.add_space(12.0);
                let title = RichText::new(tr("Modules, Wi-Fi and updates"));
                ui.label(title.font(heading(15.0)).color(p.ink));
                note(ui, hint);
                ui.add_space(8.0);
            });
        });
    });
    let rect = row.response.rect;
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, p.line));
}

impl Content for Service {
    fn leave(&mut self, link: &Link) {
        self.panel.leave(link);
    }

    fn quit(&mut self, bridge: &Bridge) {
        self.panel.quit(bridge);
    }

    fn open(&mut self, _cx: &mut Cx<'_>) {
        self.panel.reset();
        self.history = history::History::default();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let p = Palette::get();
        if let Some(event) = cx.nav.event.take() {
            self.tab = Tab::Diagnostics;
            self.diagnostics.open(event);
        }
        let Panels {
            page: left,
            side: right,
        } = split_panel(ui.max_rect().expand(MARGIN));
        ui.painter().rect_filled(left, 0.0, p.page);
        ui.painter()
            .vline(right.left(), right.y_range(), Stroke::new(1.0, p.line));
        ui.scope_builder(UiBuilder::new().max_rect(left.shrink(32.0)), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("service-list")
                .auto_shrink(false)
                .show(ui, |ui| self.list(ui, cx));
        });
        ui.scope_builder(UiBuilder::new().max_rect(right.shrink(MARGIN)), |ui| {
            let tabs = [
                Choice::new(Tab::Tests, tr("Tests")),
                Choice::new(Tab::Diagnostics, tr("Diagnostics")),
            ];
            kit::segmented(ui, &mut self.tab, &tabs);
            ui.add_space(12.0);
            egui::ScrollArea::vertical()
                .id_salt(("service", self.tab == Tab::Tests))
                .auto_shrink(false)
                .show(ui, |ui| match self.tab {
                    Tab::Tests => self.panel.show(ui, cx),
                    Tab::Diagnostics => self.diagnostics.show(ui, cx, &self.panel),
                });
        });
    }
}

#[cfg(test)]
mod tests;
