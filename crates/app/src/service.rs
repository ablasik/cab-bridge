//! Tests and diagnosis of the desk.

mod diagnostics;
mod history;
mod tests_panel;

pub use tests_panel::Panel;

use cab_bridge::state::Bridge;
use cab_bridge_ui as kit;
use egui::Ui;

use crate::i18n::tr;
use crate::live::{Link, View};
use crate::page::{Content, Cx};
use cab_bridge_ui::INSET;

#[derive(Default)]
pub struct Service {
    panel: Panel,
    diagnostics: diagnostics::Diagnostics,
    history: history::History,
}

impl Service {
    /// In every frame, whatever page is open: the minute before a fault is of use after it.
    pub fn follow(&mut self, v: &View, now: f64) {
        self.history.follow(v, now);
    }

    fn list(&mut self, ui: &mut Ui, cx: &Cx<'_>) {
        let hint = tr("Connect the desk and close the game before testing.");
        kit::page_title(ui, tr("Service"), Some(hint));
        self.panel.show(ui, cx);
        self.history.show(ui, cx.v);
    }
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
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        if let Some(event) = cx.nav.event.take() {
            self.diagnostics.open(event);
        }
        let kit::Panels { page, side } = kit::page(ui, ui.max_rect().expand(INSET));
        kit::column(ui, page, "service", |ui| {
            kit::scroll(ui, "service", |ui| self.list(ui, cx));
        });
        kit::column(ui, side, "diagnostics", |ui| {
            kit::title(ui, tr("Diagnostics"), None);
            kit::scroll(ui, "diagnostics", |ui| {
                self.diagnostics.show(ui, cx, &self.panel);
            });
        });
    }
}

#[cfg(test)]
mod tests;
