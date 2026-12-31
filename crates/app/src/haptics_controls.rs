//! The number fields of the haptics editor, made from those of the kit.

use std::ops::RangeInclusive;

use crate::number::whole;
use cab_bridge_ui as kit;
use egui::Ui;

/// Hundredths as they are typed and shown.
pub fn numeric(value: i32) -> String {
    crate::readout::fixed(f64::from(value) / 100.0, 2)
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
    let caption = ui.label(egui::RichText::new(label).size(cab_bridge_ui::size::NOTE));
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
