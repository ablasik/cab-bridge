//! The controls of the haptics editor, made from those of the kit.

use std::ops::RangeInclusive;

use crate::number::whole;
use dragon_bridge_ui as kit;
use egui::{Response, Ui};
use egui_lucide::Lucide;

/// A button that may have an icon before its text.
pub fn button(
    ui: &mut Ui,
    picture: Option<Lucide>,
    text: &str,
    kind: kit::Button,
    enabled: bool,
) -> Response {
    let button = |ui: &mut Ui| match picture {
        Some(picture) => kit::button(ui, (kit::icon(picture, 16.0, kind.ink()), text), kind),
        None => kit::button(ui, text, kind),
    };
    ui.add_enabled_ui(enabled, button).inner
}

/// A button that shows only an icon.
pub fn icon_button(ui: &mut Ui, picture: Lucide, name: &str, enabled: bool) -> Response {
    let kind = kit::Button::Normal;
    let button = |ui: &mut Ui| kit::button(ui, kit::icon(picture, 16.0, kind.ink()), kind);
    let response = ui.add_enabled_ui(enabled, button).inner;
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    response.on_hover_text(name)
}

/// Hundredths as they are typed and shown.
pub fn numeric(value: i32) -> String {
    format!("{:.2}", f64::from(value) / 100.0)
}

/// What a field for a value in hundredths shows.
pub struct Field<'a> {
    pub label: &'a str,
    pub value: i32,
    pub range: RangeInclusive<i32>,
    pub enabled: bool,
}

/// A field for a value in hundredths. It commits when it is left, so that a minus sign or a
/// decimal separator can be typed first. Returns the new value.
pub fn field(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    of: Field<'_>,
) -> Option<i32> {
    let Field {
        label,
        value,
        range,
        enabled,
    } = of;
    let id = ui.make_persistent_id(salt);
    let mut text: String = ui
        .data(|d| d.get_temp(id))
        .unwrap_or_else(|| numeric(value));
    let caption = ui.label(egui::RichText::new(label).size(13.0));
    let response = ui
        .add_enabled_ui(enabled, |ui| kit::text_field(ui, &mut text, ""))
        .inner
        .labelled_by(caption.id);
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    if !response.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        return None;
    }
    parsed(&text, range).filter(|v| *v != value)
}

fn parsed(text: &str, range: RangeInclusive<i32>) -> Option<i32> {
    let number: f64 = text.trim().replace(',', ".").parse().ok()?;
    let hundredths = (number * 100.0).round();
    let (min, max) = (f64::from(*range.start()), f64::from(*range.end()));
    (number.is_finite() && min <= max).then(|| whole(hundredths.clamp(min, max)))
}
