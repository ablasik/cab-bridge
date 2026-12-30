//! The texts of a page, from its title to the quiet notes.

use egui::{Color32, RichText, Ui};
use egui_lucide::Lucide;

use super::controls::icon;
use crate::fonts::heading;
use crate::theme::{Palette, size};

/// The title of a page, with what the page is for.
pub fn page_title(ui: &mut Ui, text: &str, hint: Option<&str>) {
    head(ui, text, size::PAGE, hint);
}

/// The title of a panel, with what the panel is for.
pub fn title(ui: &mut Ui, text: &str, hint: Option<&str>) {
    head(ui, text, size::TITLE, hint);
}

/// The title of a panel that says how things are, with an icon for it.
pub fn status_title(ui: &mut Ui, picture: Lucide, color: Color32, text: &str, hint: &str) {
    let ink = Palette::get().ink;
    ui.horizontal(|ui| {
        // As high as the letters, so that the icon stands in their middle.
        ui.set_min_height(size::TITLE * 1.3);
        ui.add(icon(picture, size::TITLE, color));
        ui.label(RichText::new(text).font(heading(size::TITLE)).color(ink));
    });
    note(ui, hint);
    ui.add_space(12.0);
}

/// The same space follows every title, so that all pages begin at the same height.
fn head(ui: &mut Ui, text: &str, size: f32, hint: Option<&str>) {
    let ink = Palette::get().ink;
    ui.label(RichText::new(text).font(heading(size)).color(ink));
    if let Some(hint) = hint {
        note(ui, hint);
    }
    ui.add_space(12.0);
}

/// The name of a part of a page.
pub fn subtitle(ui: &mut Ui, text: &str) {
    let ink = Palette::get().ink;
    ui.label(RichText::new(text).font(heading(size::NAME)).color(ink));
}

/// Quiet text that explains something.
pub fn note(ui: &mut Ui, text: impl Into<String>) {
    let text = RichText::new(text).size(size::NOTE);
    ui.label(text.color(Palette::get().dim));
}

/// A value or word that stands out from the text round it.
pub fn strong(text: impl Into<String>) -> RichText {
    let text = RichText::new(text).font(heading(size::BODY));
    text.color(Palette::get().ink)
}

/// How a share from 0 to 1 is written everywhere.
pub fn percent(part: f32) -> String {
    format!("{:.0} %", part * 100.0)
}
