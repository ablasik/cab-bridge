//! Tests and diagnosis of the desk.

mod diagnostics;
mod history;
mod tests_panel;

pub use tests_panel::Panel;

use cab_bridge::state::Bridge;
use cab_bridge_scene::Side;
use cab_bridge_ui as kit;
use cab_bridge_ui::Choice;
use egui::Ui;
use egui_lucide::Lucide;

use crate::i18n::tr;
use crate::live::{Link, View};
use crate::page::{Content, Cx, Page};
use crate::twin;
use crate::widgets::{self, side_name};
use cab_bridge_ui::{INSET, jump};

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
        let hint = tr("Connect the desk and close the game before testing.");
        kit::page_title(ui, tr("Service"), Some(hint));
        kit::list_line(ui);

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

/// The way to the page of the controller.
fn controller_row(ui: &mut Ui, v: &View) {
    let title = tr("Modules, Wi-Fi and updates");
    let hint = widgets::controller_hint(v);
    kit::setting_row(ui, Some(Lucide::Cpu), title, Some(&hint), |ui| {
        widgets::controller_button(ui, v);
    });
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
        if let Some(event) = cx.nav.event.take() {
            self.tab = Tab::Diagnostics;
            self.diagnostics.open(event);
        }
        let kit::Panels { page, side } = kit::page(ui, ui.max_rect().expand(INSET));
        kit::column(ui, page, "service", |ui| {
            kit::scroll(ui, "service", |ui| self.list(ui, cx));
        });
        kit::column(ui, side, "check", |ui| {
            kit::title(ui, tr("Check the desk"), None);
            let tabs = [
                Choice::new(Tab::Tests, tr("Tests")),
                Choice::new(Tab::Diagnostics, tr("Diagnostics")),
            ];
            kit::segmented(ui, &mut self.tab, &tabs);
            ui.add_space(12.0);
            let salt = ("service", self.tab == Tab::Tests);
            kit::scroll(ui, salt, |ui| match self.tab {
                Tab::Tests => self.panel.show(ui, cx),
                Tab::Diagnostics => self.diagnostics.show(ui, cx, &self.panel),
            });
        });
    }
}

#[cfg(test)]
mod tests;
