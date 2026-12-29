//! Small controls of the profile editor that several tabs use.

use dragon_bridge_ui as kit;
use egui::{Align2, Color32, FontId, Response, Sense, Stroke, Ui, pos2, vec2};
use egui_lucide::Lucide;

use crate::i18n::{self, tr};
use crate::widgets::{heading, icon, note};
use dragon_bridge_ui::Palette;

pub fn icon_button(ui: &mut Ui, picture: Lucide, name: &str) -> Response {
    colored_button(ui, picture, name, Palette::get().ink)
}

/// The red bin that takes an entry away.
pub fn remove_button(ui: &mut Ui, name: &str) -> Response {
    colored_button(ui, Lucide::Trash, name, Palette::get().danger)
}

fn colored_button(ui: &mut Ui, picture: Lucide, name: &str, color: Color32) -> Response {
    let p = Palette::get();
    let (rect, button) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    let enabled = ui.is_enabled();
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    if button.hovered() || button.has_focus() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    icon(ui, picture, rect.center(), 15.0, color);
    button.on_hover_text(name)
}

/// A text field. `max` cuts what is typed, never what a file already holds.
pub fn text(ui: &mut Ui, value: &mut String, hint: &str, max: Option<usize>) -> Response {
    let response = kit::text_field(ui, value, hint);
    if let Some(max) = max.filter(|_| response.changed())
        && let Some((end, _)) = value.char_indices().nth(max)
    {
        value.truncate(end);
    }
    response
}

/// A labelled text field, as a row of a tab.
pub fn text_row(ui: &mut Ui, label: &str, value: &mut String, hint: &str) {
    kit::row(ui, label, |ui| text(ui, value, hint, None));
}

/// A number that keeps what the file holds until it is edited.
pub fn number<T: egui::emath::Numeric>(
    ui: &mut Ui,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    speed: f64,
) -> Response {
    kit::number_field(ui, value, range, speed)
}

pub fn any_number(ui: &mut Ui, value: &mut f64) -> Response {
    number(ui, value, f64::MIN..=f64::MAX, 0.1)
}

/// A number that may be left empty.
pub fn optional(ui: &mut Ui, value: &mut Option<f64>, hint: &str) -> Response {
    // What is being typed ("-", "1.") stays as long as the value it was typed over.
    let id = ui.next_auto_id().with("typed");
    let typed = ui.data(|d| d.get_temp::<(String, Option<f64>)>(id));
    let mut shown = match typed {
        Some((shown, of)) if of == *value => shown,
        _ => value.map(|v| v.to_string()).unwrap_or_default(),
    };
    let response = text(ui, &mut shown, hint, None);
    if response.changed()
        && let Some(new) = parse_optional(&shown)
    {
        *value = new;
    }
    ui.data_mut(|d| d.insert_temp(id, (shown, *value)));
    response
}

/// Some(None) for an empty field, None for what is not a number yet.
fn parse_optional(text: &str) -> Option<Option<f64>> {
    let text = text.trim().replace(',', ".");
    if text.is_empty() {
        return Some(None);
    }
    text.parse().ok().filter(|v: &f64| v.is_finite()).map(Some)
}

/// A choice among named values. A value that is not among them stays until another one is chosen.
pub fn choose<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: &str,
    value: &mut T,
    options: &[(T, &str)],
) -> Response {
    let labels: Vec<&str> = options.iter().map(|(_, label)| tr(label)).collect();
    let mut selected = place_of(*value, options);
    let response = kit::dropdown(ui, id, &mut selected, &labels);
    *value = options[selected].0;
    response
}

/// The options name every value.
pub fn place_of<T: PartialEq>(value: T, options: &[(T, &str)]) -> usize {
    options.iter().position(|(v, _)| *v == value).unwrap_or(0)
}

/// A dropdown that does something with the chosen entry instead of showing it.
pub fn pick(ui: &mut Ui, id: &str, placeholder: &str, entries: &[&str]) -> Option<usize> {
    let mut all = vec![placeholder];
    all.extend_from_slice(entries);
    let mut selected = 0;
    kit::dropdown(ui, id, &mut selected, &all)
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, placeholder));
    selected.checked_sub(1)
}

/// "3/9 axes" with the button that adds one. True when it was pressed.
pub fn head(ui: &mut Ui, count: &str, add: &str, free: bool) -> bool {
    ui.horizontal(|ui| {
        note(ui, count);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(free, |ui| kit::button(ui, add, kit::Button::Normal))
                .inner
                .clicked()
        })
        .inner
    })
    .inner
}

pub fn empty(ui: &mut Ui, text: &str) {
    ui.add_space(32.0);
    ui.vertical_centered(|ui| note(ui, text));
}

/// The head of an entry that opens and closes. True when it is to be removed.
pub fn entry(
    ui: &mut Ui,
    open: &mut Option<usize>,
    at: usize,
    index: Option<u8>,
    name: &str,
    details: &[String],
) -> bool {
    let p = Palette::get();
    let shown = *open == Some(at);
    let name = if name.is_empty() { tr("Unnamed") } else { name };
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    row.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, shown, name));
    if row.hovered() || row.has_focus() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    let y = rect.center().y;
    let chevron = if shown {
        Lucide::ChevronDown
    } else {
        Lucide::ChevronRight
    };
    icon(ui, chevron, pos2(rect.left() + 14.0, y), 14.0, p.dim);
    let small = FontId::proportional(12.0);
    let mut x = rect.left() + 30.0;
    if let Some(index) = index {
        let at = pos2(x, y);
        ui.painter()
            .text(at, Align2::LEFT_CENTER, index, small.clone(), p.dim);
        x += 28.0;
    }
    let mut right = rect.right() - 44.0;
    for detail in details.iter().rev() {
        let at = pos2(right, y);
        let text = ui
            .painter()
            .text(at, Align2::RIGHT_CENTER, detail, small.clone(), p.dim);
        right = text.left() - 12.0;
    }
    let galley = ui.painter().layout_job({
        let mut job = egui::text::LayoutJob::simple_singleline(name.into(), heading(14.0), p.ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - x).max(20.0));
        job
    });
    ui.painter()
        .galley(pos2(x, y - galley.size().y / 2.0), galley, p.ink);

    let trash = egui::Rect::from_center_size(pos2(rect.right() - 20.0, y), vec2(28.0, 28.0));
    let removed = ui
        .scope_builder(egui::UiBuilder::new().max_rect(trash), |ui| {
            let label = i18n::format("Remove {name}", &[("name", name)]);
            remove_button(ui, &label).clicked()
        })
        .inner;
    if row.clicked() && !removed {
        *open = (!shown).then_some(at);
    }
    removed
}

/// The frame round one entry of a list.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = Palette::get();
    egui::Frame::new()
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(8.0)
        .inner_margin(6.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// The hint of a topic field.
pub fn example(topic: &str) -> String {
    i18n::format("e.g. {topic}", &[("topic", topic)])
}

/// The first index that nothing uses.
pub fn free_index(used: impl Iterator<Item = u8> + Clone) -> u8 {
    (0..u8::MAX)
        .find(|i| !used.clone().any(|u| u == *i))
        .unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_field_is_no_value_and_half_a_number_changes_nothing() {
        assert_eq!(parse_optional(" "), Some(None));
        assert_eq!(parse_optional("2,5"), Some(Some(2.5)));
        assert_eq!(parse_optional("-"), None);
        assert_eq!(free_index([0, 2].into_iter()), 1);
    }
}
