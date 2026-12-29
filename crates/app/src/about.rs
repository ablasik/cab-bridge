//! The box about the app, with the licences of what it is made of.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

use dragon_bridge_ui as kit;
use egui::{Context, OpenUrl, RichText, Ui, vec2};
use egui_lucide::Lucide;

use crate::i18n::{format, tr};
use crate::log_drawer::tool;
use crate::page::Cx;
use crate::widgets::{heading, note};
use dragon_bridge_ui::Palette;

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
    pub fn show(&mut self, ctx: &Context, cx: &mut Cx<'_>) -> bool {
        let shown = egui::Modal::new(egui::Id::unique("about")).show(ctx, |ui| {
            let screen = ui.ctx().content_rect().size();
            ui.set_width(if self.licences { 640.0 } else { 350.0 });
            let mut close = false;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                close = tool(ui, Lucide::X, tr("Close"));
            });
            // Without the minimum the box keeps the height of the view before.
            egui::ScrollArea::vertical()
                .max_height(screen.y - 120.0)
                .min_scrolled_height(screen.y - 120.0)
                .show(ui, |ui| {
                    if self.licences {
                        self.licences_view(ui, screen.y);
                    } else {
                        self.about(ui, cx);
                    }
                });
            close
        });
        !(shown.inner || shown.should_close())
    }

    fn about(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let p = Palette::get();
        let v = cx.v;
        ui.vertical_centered(|ui| {
            logo(ui);
            let name = RichText::new("DragonBridge").font(heading(20.0));
            ui.label(name.color(p.ink));
            note(ui, std::format!("v{VERSION}"));
            ui.add_space(8.0);
            note(ui, tr("Bridge between your hardware and the rails"));
        });
        ui.add_space(12.0);
        let port = v.port.as_deref().unwrap_or("---");
        let mqtt = if v.game { "MQTT" } else { "MQTT: ---" };
        let sending = dragon_bridge::commands::bridge::get_bridge_mode(&cx.link.bridge)
            == dragon_bridge::settings::BridgeMode::Mqtt;
        centred(ui, "badges", |ui| {
            badge(
                ui,
                &format("Serial: {port}", &[("port", port)]),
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
            .corner_radius(6)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (label, value) in [(tr("Profile"), vehicle), (tr("Uptime"), &uptime)] {
                    egui::Sides::new().shrink_right().wrap().show(
                        ui,
                        |ui| note(ui, label),
                        |ui| ui.label(RichText::new(value).size(13.0).color(p.ink)),
                    );
                }
            });
        ui.add_space(12.0);
        centred(ui, "links", |ui| {
            for (label, url) in [
                ("GitHub", "https://github.com/ablasik/dragon-bridge"),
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
        crate::widgets::title(ui, tr("Licences"));
        note(
            ui,
            tr("Licence notices of the libraries in the installer and in the firmware."),
        );
        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .id_salt("licences")
            .max_height(height * 0.6)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let ink = Palette::get().ink;
                let show = |ui: &mut Ui, text: &str| {
                    let text = RichText::new(text).monospace().size(12.0).color(ink);
                    ui.add(egui::Label::new(text).wrap());
                };
                ui.collapsing("DragonBridge · MIT", |ui| show(ui, OWN));
                for e in &LIST.entries {
                    let name = std::format!("{} {}", e.name, e.version);
                    let mut title = std::format!("{} · {}", name.trim_end(), e.license);
                    // A header does not wrap, and a long one would make the box wider.
                    if let Some((cut, _)) = title.char_indices().nth(72) {
                        title.truncate(cut);
                        title.push('…');
                    }
                    ui.push_id((&e.kind, &e.name, &e.version), |ui| {
                        ui.collapsing(title, |ui| {
                            for text in e.texts.iter().filter_map(|t| LIST.texts.get(t)) {
                                show(ui, text);
                            }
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
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(10, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.0).color(ink));
        });
}

/// The D of the logo without its tile.
fn logo(ui: &mut Ui) {
    let p = Palette::get();
    let [r, g, b, _] = p.primary.to_array();
    let svg = std::format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="160 160 704 704"><path fill="#f0b429" d="M232 208H352V816H232Z"/><path fill="#{r:02x}{g:02x}{b:02x}" d="M408 208H488A304 304 0 0 1 488 816H408V696H488A184 184 0 0 0 488 328H408Z"/></svg>"##
    );
    let uri = std::format!("bytes://about-{r:02x}.svg");
    ui.add(egui::Image::from_bytes(uri, svg.into_bytes()).fit_to_exact_size(vec2(96.0, 96.0)));
}
