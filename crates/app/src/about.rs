//! The box about the app, with the licences of what it is made of.

use std::collections::HashMap;
use std::sync::LazyLock;

use cab_bridge_ui as kit;
use egui::{Context, OpenUrl, RichText, Ui, vec2};
use egui_lucide::Lucide;

use crate::i18n::tr;
use crate::logo;
use cab_bridge_ui::Palette;
use cab_bridge_ui::note;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Written by `cargo tool licenses`.
const LICENSES: &str = include_str!("../assets/licenses.json");
const OWN: &str = include_str!("../../../LICENSE");

#[derive(serde::Deserialize)]
struct Entry {
    kind: String,
    name: String,
    version: String,
    license: String,
    /// Numbers in `texts`.
    texts: Vec<String>,
}

#[derive(Default, serde::Deserialize)]
struct Licences {
    entries: Vec<Entry>,
    texts: HashMap<String, String>,
}

/// Read when somebody opens it.
static LIST: LazyLock<Licences> = LazyLock::new(|| {
    serde_json::from_str(LICENSES).unwrap_or_else(|e| {
        tracing::error!(cause = %e, "The list of licences cannot be read");
        Licences::default()
    })
});

#[derive(Default)]
pub struct About {
    licences: bool,
}

impl About {
    /// False once it was closed.
    pub fn show(&mut self, ctx: &Context) -> bool {
        let shown = {
            let screen = ctx.content_rect().size();
            let width = if self.licences { 640.0 } else { 380.0 };
            kit::dialog(ctx, egui::Id::unique("about"), width, |ui| {
                let mut close = false;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    close =
                        kit::icon_button(ui, Lucide::X, tr("Close"), Palette::get().ink).clicked();
                });
                if self.licences {
                    self.licences_view(ui, screen.y);
                    return close;
                }
                // Without the minimum, the box keeps the height of the previous view.
                egui::ScrollArea::vertical()
                    .max_height(screen.y - 160.0)
                    .min_scrolled_height(screen.y - 160.0)
                    .show(ui, |ui| {
                        self.about(ui);
                    });
                close
            })
        };
        !(shown.inner || shown.closed)
    }

    fn about(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(72.0, 72.0), egui::Sense::hover());
            logo::mark(ui, rect);
            ui.add_space(8.0);
            let (rect, _) = ui.allocate_exact_size(logo::word_size(34.0), egui::Sense::hover());
            logo::word(ui, rect);
            note(ui, std::format!("v{VERSION}"));
            ui.add_space(8.0);
            note(ui, tr("Bridge between your hardware and the rails"));
        });
        ui.add_space(12.0);
        centred(ui, "links", |ui| {
            for (label, url) in [
                ("GitHub", "https://github.com/ablasik/cab-bridge"),
                ("Discord", "https://discord.gg/simrail"),
            ] {
                if ui.link(label).clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(url));
                }
            }
            if ui.link(tr("Licences")).clicked() {
                self.licences = true;
            }
        });
        ui.add_space(8.0);
        ui.vertical_centered(|ui| note(ui, tr("Made in Poland")));
    }

    fn licences_view(&mut self, ui: &mut Ui, height: f32) {
        let hint = tr("Licence notices of the libraries in the installer and in the firmware.");
        kit::title(ui, tr("Licences"), Some(hint));
        let room = vec2(ui.available_width(), height * 0.6);
        ui.allocate_ui(room, |ui| {
            kit::scroll(ui, "licences", |ui| {
                let id = egui::Id::unique("own licence");
                kit::folding_row(ui, id, "CabBridge · MIT", |ui| licence_text(ui, OWN));
                LIST.entries.iter().for_each(|e| entry(ui, e));
            });
        });
        ui.add_space(8.0);
        if kit::button(ui, tr("Back"), kit::Button::Normal).clicked() {
            self.licences = false;
        }
    }
}

/// A library, with its notices below when it is open.
fn entry(ui: &mut Ui, e: &Entry) {
    let name = std::format!("{} {}", e.name, e.version);
    let title = std::format!("{} · {}", name.trim_end(), e.license);
    let id = egui::Id::unique((&e.kind, &e.name, &e.version));
    kit::folding_row(ui, id, &title, |ui| {
        let texts = e.texts.iter().filter_map(|t| LIST.texts.get(t));
        texts.for_each(|text| licence_text(ui, text));
    });
}

fn licence_text(ui: &mut Ui, text: &str) {
    let ink = Palette::get().ink;
    let text = RichText::new(text)
        .monospace()
        .size(cab_bridge_ui::size::SMALL)
        .color(ink);
    ui.add(egui::Label::new(text).wrap());
}

/// A row centred on the width it had in the previous frame.
fn centred(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    let id = ui.scope_id().with(id);
    let known: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - known) / 2.0).max(0.0));
        let width = ui.scope(add).response.rect.width();
        if (width - known).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, width));
            ui.ctx().request_repaint();
        }
    });
}
