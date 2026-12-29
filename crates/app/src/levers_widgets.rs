//! Pieces of the lever panel.

use egui::{Align, Layout, RichText, Stroke, Ui, vec2};
use egui_lucide::Lucide;

use crate::widgets::{heading, icon, note};
use dragon_bridge_ui::Palette;

/// One setting: its name with something at the end of the line, what it means, its control.
pub fn setting<R>(
    ui: &mut Ui,
    first: bool,
    title: &str,
    hint: Option<&str>,
    aside: impl FnOnce(&mut Ui),
    add: impl FnOnce(&mut Ui, egui::Id) -> R,
) -> R {
    let p = Palette::get();
    ui.add_space(if first { 12.0 } else { 16.0 });
    if !first {
        let (line, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter()
            .hline(line.x_range(), line.top(), Stroke::new(1.0, p.line));
        ui.add_space(14.0);
    }
    let id = ui
        .horizontal(|ui| {
            let text = RichText::new(title).font(heading(15.0)).color(p.ink);
            let id = ui.label(text).id;
            ui.with_layout(Layout::right_to_left(Align::Center), aside);
            id
        })
        .inner;
    if let Some(hint) = hint {
        note(ui, hint);
    }
    ui.add_space(8.0);
    add(ui, id)
}

/// A framed warning, with an explanation below its title.
pub fn alert(ui: &mut Ui, bad: bool, title: &str, text: Option<&str>) {
    let p = Palette::get();
    let color = if bad { p.danger } else { p.ink };
    ui.add_space(10.0);
    egui::Frame::new()
        .stroke(Stroke::new(1.0, if bad { p.danger } else { p.line }))
        .corner_radius(8.0)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (at, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                icon(ui, Lucide::TriangleAlert, at.center(), 16.0, color);
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(14.0).strong().color(color));
                    if let Some(text) = text {
                        note(ui, text);
                    }
                });
            });
        });
}
