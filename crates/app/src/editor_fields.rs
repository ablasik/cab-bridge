//! Small controls of the profile editor that several tabs use.

use crate::i18n::Value;
use dragon_bridge_ui as kit;
use dragon_bridge_ui::Choice;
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

/// What stands in a number field, and the value it was typed over.
#[derive(Clone)]
struct Typed {
    shown: String,
    over: Option<f64>,
}

/// A number that may be left empty.
pub fn optional(ui: &mut Ui, value: &mut Option<f64>, hint: &str) -> Response {
    // What is being typed ("-", "1.") stays as long as the value it was typed over.
    let id = ui.next_auto_id().with("typed");
    let typed = ui.data(|d| d.get_temp::<Typed>(id));
    let mut shown = match typed {
        Some(typed) if typed.over == *value => typed.shown,
        _ => value.map_or_default(|v| v.to_string()),
    };
    let response = text(ui, &mut shown, hint, None);
    if response.changed() {
        match parse_optional(&shown) {
            Number::Empty => *value = None,
            Number::Given(new) => *value = Some(new),
            Number::Unfinished => {}
        }
    }
    let over = *value;
    ui.data_mut(|d| d.insert_temp(id, Typed { shown, over }));
    response
}

/// What a field for a number holds that may also be empty.
#[derive(Debug, PartialEq)]
enum Number {
    Empty,
    Given(f64),
    /// Not a number yet.
    Unfinished,
}

fn parse_optional(text: &str) -> Number {
    let text = text.trim().replace(',', ".");
    if text.is_empty() {
        return Number::Empty;
    }
    let number = text.parse().ok().filter(|v: &f64| v.is_finite());
    number.map_or(Number::Unfinished, Number::Given)
}

/// A choice among named values. A value that is not among them stays until another one is chosen.
pub fn choose<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: &str,
    value: &mut T,
    options: &[Choice<T>],
) -> Response {
    let labels: Vec<&str> = options.iter().map(|o| tr(o.label)).collect();
    let mut selected = place_of(*value, options);
    let response = kit::dropdown(ui, id, &mut selected, &labels);
    if let Some(chosen) = options.get(selected) {
        *value = chosen.value;
    }
    response
}

/// The options name every value.
pub fn place_of<T: Copy + PartialEq>(value: T, options: &[Choice<T>]) -> usize {
    options.iter().position(|o| o.value == value).unwrap_or(0)
}

/// The label of a value. The options name every value.
pub fn label_of<'a, T: Copy + PartialEq>(value: T, options: &[Choice<'a, T>]) -> &'a str {
    let named = options.iter().find(|o| o.value == value);
    named.or_else(|| options.first()).map_or("", |o| o.label)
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

/// What the head of one entry of a list shows.
pub struct Entry<'a> {
    /// Its place in the list.
    pub at: usize,
    pub index: Option<u8>,
    pub name: &'a str,
    pub details: &'a [String],
}

/// The head of an entry that opens and closes. True when it is to be removed.
pub fn entry(ui: &mut Ui, open: &mut Option<usize>, head: &Entry<'_>) -> bool {
    let &Entry {
        at,
        index,
        name,
        details,
    } = head;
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
            let label = i18n::format("Remove {name}", &[Value::new("name", name)]);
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
    i18n::format("e.g. {topic}", &[Value::new("topic", topic)])
}

/// The first index that nothing uses.
/// The open entry of a list once the one at `gone` is taken out.
pub fn after_removal(open: Option<usize>, gone: usize) -> Option<usize> {
    open.filter(|at| *at != gone)
        .map(|at| at - usize::from(at > gone))
}

pub fn free_index(used: impl Iterator<Item = u8>) -> u8 {
    let used: Vec<u8> = used.collect();
    (0..u8::MAX).find(|i| !used.contains(i)).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_field_is_no_value_and_half_a_number_changes_nothing() {
        assert_eq!(parse_optional(" "), Number::Empty);
        assert_eq!(parse_optional("2,5"), Number::Given(2.5));
        assert_eq!(parse_optional("-"), Number::Unfinished);
        assert_eq!(free_index([0, 2].into_iter()), 1);
        assert_eq!(
            [0, 1, 2].map(|gone| after_removal(Some(1), gone)),
            [Some(0), None, Some(1)]
        );
    }
}
