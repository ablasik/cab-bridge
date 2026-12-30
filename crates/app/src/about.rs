//! The box about the app, with the licences of what it is made of.

use crate::i18n::Value;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

use cab_bridge_ui as kit;
use egui::{Context, OpenUrl, RichText, Ui, vec2};
use egui_lucide::Lucide;

use crate::i18n::{format, tr};
use crate::logo;
use crate::page::Cx;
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
    pub fn show(&mut self, ctx: &Context, cx: &Cx<'_>) -> bool {
        let shown = {
            let screen = ctx.content_rect().size();
            let width = if self.licences { 640.0 } else { 380.0 };
            kit::dialog(ctx, egui::Id::unique("about"), width, |ui| {
                let mut close = false;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    close =
                        kit::icon_button(ui, Lucide::X, tr("Close"), Palette::get().ink).clicked();
                });
                // Without the minimum the box keeps the height of the view before.
                egui::ScrollArea::vertical()
                    .max_height(screen.y - 160.0)
                    .min_scrolled_height(screen.y - 160.0)
                    .show(ui, |ui| {
                        if self.licences {
                            self.licences_view(ui, screen.y);
                        } else {
                            self.about(ui, cx);
                        }
                    });
                close
            })
        };
        !(shown.inner || shown.closed)
    }

    fn about(&mut self, ui: &mut Ui, cx: &Cx<'_>) {
        let p = Palette::get();
        let v = cx.v;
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
        let port = v.port.as_deref().unwrap_or("---");
        let mqtt = if v.game { "MQTT" } else { "MQTT: ---" };
        let sending = cab_bridge::commands::bridge::get_bridge_mode(cx.link.bridge())
            == cab_bridge::settings::BridgeMode::Mqtt;
        centred(ui, "badges", |ui| {
            badge(
                ui,
                &format("Serial: {port}", &[Value::new("port", port)]),
                v.port.is_some(),
            );
            badge(ui, mqtt, v.game);
            badge(ui, if sending { "MQTT" } else { tr("Off") }, true);
        });
        ui.add_space(12.0);
        let minutes = crate::number::index(ui.input(|i| i.time)) / 60;
        ui.ctx().request_repaint_after(Duration::from_secs(30));
        let uptime = if minutes >= 60 {
            std::format!("{}h {}m", minutes / 60, minutes % 60)
        } else {
            std::format!("{minutes}m")
        };
        let vehicle = v.profile.as_ref().map_or("—", |p| &p.name);
        egui::Frame::new()
            .fill(p.hover)
            .corner_radius(kit::FRAME)
            .inner_margin(kit::PADDING)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (label, value) in [(tr("Profile"), vehicle), (tr("Uptime"), &uptime)] {
                    egui::Sides::new().shrink_right().wrap().show(
                        ui,
                        |ui| note(ui, label),
                        |ui| {
                            ui.label(
                                RichText::new(value)
                                    .size(cab_bridge_ui::size::NOTE)
                                    .color(p.ink),
                            )
                        },
                    );
                }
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
        egui::ScrollArea::vertical()
            .id_salt("licences")
            .max_height(height * 0.6)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let id = egui::Id::unique("own licence");
                kit::folding_row(ui, id, "CabBridge · MIT", |ui| licence_text(ui, OWN));
                for e in &LIST.entries {
                    let name = std::format!("{} {}", e.name, e.version);
                    let title = std::format!("{} · {}", name.trim_end(), e.license);
                    let texts = e.texts.iter().filter_map(|t| LIST.texts.get(t));
                    ui.push_id((&e.kind, &e.name, &e.version), |ui| {
                        let id = ui.scope_id();
                        kit::folding_row(ui, id, &title, |ui| {
                            texts.for_each(|text| licence_text(ui, text));
                        });
                    });
                }
            });
        ui.add_space(8.0);
        if kit::button(ui, tr("Back"), kit::Button::Normal).clicked() {
            self.licences = false;
        }
    }
}

fn licence_text(ui: &mut Ui, text: &str) {
    let ink = Palette::get().ink;
    let text = RichText::new(text)
        .monospace()
        .size(cab_bridge_ui::size::SMALL)
        .color(ink);
    ui.add(egui::Label::new(text).wrap());
}

/// A row in the middle, by its width of the frame before.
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

fn badge(ui: &mut Ui, text: &str, active: bool) {
    let p = Palette::get();
    let (fill, ink) = if active {
        (p.primary.gamma_multiply(0.15), p.primary)
    } else {
        (p.hover, p.dim)
    };
    egui::Frame::new()
        .fill(fill)
        .corner_radius(kit::FRAME)
        .inner_margin(egui::Margin::symmetric(10, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .size(cab_bridge_ui::size::SMALL)
                    .color(ink),
            );
        });
}
