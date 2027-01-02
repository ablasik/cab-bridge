//! The fields of a form and the entries of a list in it.

use egui::{Align2, FontId, Response, Sense, Ui, pos2, vec2};
use egui_lucide::Lucide;

use super::controls::{
    Button, Choice, action, dropdown, focus_ring_at, icon_button, number_field, paint_icon, row,
    text_field, typed_number,
};
use super::layout::{controls, ends};
use super::typography::note;
use crate::fonts::heading;
use crate::text::{Value, format, tr};
use crate::theme::{ICON, Palette, RADIUS, size};

/// The red bin that takes an entry away.
pub fn remove_button(ui: &mut Ui, name: &str) -> Response {
    icon_button(ui, Lucide::Trash, name, Palette::get().danger)
}

/// Selects what a text field suggests, so that typing replaces it.
pub fn select_all(ui: &Ui, field: egui::Id, text: &str) {
    use egui::text::{CCursor, CCursorRange};
    if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), field) {
        let (start, end) = (CCursor::new(0), CCursor::new(text.chars().count()));
        state
            .cursor
            .set_char_range(Some(CCursorRange::two(start, end)));
        state.store(ui.ctx(), field);
    }
}

/// A text field. `max` cuts what is typed, never what a file already holds.
pub fn text(ui: &mut Ui, value: &mut String, hint: &str, max: Option<usize>) -> Response {
    let response = text_field(ui, value, hint);
    if let Some(max) = max.filter(|_| response.changed())
        && let Some((end, _)) = value.char_indices().nth(max)
    {
        value.truncate(end);
    }
    response
}

/// A labelled text field, as a row in a tab.
pub fn text_row(ui: &mut Ui, label: &str, value: &mut String, hint: &str) {
    row(ui, label, |ui| text(ui, value, hint, None));
}

/// A number that keeps what the file holds until it is edited.
pub fn number<T: egui::emath::Numeric>(
    ui: &mut Ui,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    speed: f64,
) -> Response {
    number_field(ui, value, range, speed)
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
    let typing = ui.memory(|m| m.has_focus(response.id));
    ui.data_mut(|d| {
        if typing {
            d.insert_temp(id, Typed { shown, over });
        } else {
            // Shows the value again, also when the text was no number.
            d.remove::<Typed>(id);
        }
    });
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
    if text.trim().is_empty() {
        return Number::Empty;
    }
    typed_number(text).map_or(Number::Unfinished, Number::Given)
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
    let response = dropdown(ui, id, &mut selected, &labels);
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
    dropdown(ui, id, &mut selected, &all)
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, placeholder));
    selected.checked_sub(1)
}

/// "3/9 axes" with the button that adds one. True when it was pressed.
pub fn head(ui: &mut Ui, count: &str, add: &str, free: bool) -> bool {
    controls(ui, |ui| {
        ends(
            ui,
            |ui| note(ui, count),
            |ui| action(ui, Some(Lucide::Plus), add, Button::Normal, free).clicked(),
        )
    })
}

pub fn empty(ui: &mut Ui, text: &str) {
    ui.add_space(24.0);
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
        ui.painter().rect_filled(rect, RADIUS, p.hover);
    }
    focus_ring_at(ui, &row, rect.shrink(2.0));
    let y = rect.center().y;
    let chevron = if shown {
        Lucide::ChevronDown
    } else {
        Lucide::ChevronRight
    };
    paint_icon(ui, chevron, pos2(rect.left() + 14.0, y), ICON, p.dim);
    let small = FontId::proportional(size::NOTE);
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
        let mut job =
            egui::text::LayoutJob::simple_singleline(name.into(), heading(size::NAME), p.ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - x).max(20.0));
        job
    });
    ui.painter()
        .galley(pos2(x, y - galley.size().y / 2.0), galley, p.ink);

    let trash = egui::Rect::from_center_size(pos2(rect.right() - 20.0, y), vec2(28.0, 28.0));
    let removed = ui
        .scope_builder(egui::UiBuilder::new().max_rect(trash), |ui| {
            let label = format("Remove {name}", &[Value::new("name", name)]);
            remove_button(ui, &label).clicked()
        })
        .inner;
    if row.clicked() && !removed {
        *open = (!shown).then_some(at);
    }
    removed
}

#[cfg(test)]
mod tests {
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    use super::*;

    struct Numbers {
        given: f64,
        maybe: Option<f64>,
        other_page: bool,
    }

    fn window() -> Harness<'static, Numbers> {
        let numbers = Numbers {
            given: 5.0,
            maybe: Some(5.0),
            other_page: false,
        };
        let mut window = Harness::new_ui_state(
            |ui, n: &mut Numbers| {
                // The faces are there from the next pass on.
                if ui.ctx().cumulative_pass_nr() == 0 {
                    return crate::install(ui.ctx());
                }
                if n.other_page {
                    return;
                }
                let given = ui.label("Given").id;
                number(ui, &mut n.given, -10.0..=10.0, 0.1).labelled_by(given);
                let maybe = ui.label("Maybe").id;
                optional(ui, &mut n.maybe, "").labelled_by(maybe);
            },
            numbers,
        );
        window.run();
        window
    }

    /// One key after the other, over what stands there.
    fn type_over(window: &mut Harness<Numbers>, role: Role, label: &str, text: &str) {
        window.get_by_role_and_label(role, label).focus();
        window.run();
        window.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        window.run();
        for key in text.chars() {
            window.event(egui::Event::Text(key.to_string()));
            window.run();
        }
    }

    #[test]
    fn a_number_can_be_typed_with_a_comma() {
        let mut window = window();
        for (text, number) in [("0,8", 0.8), ("0.7", 0.7), ("-1,5", -1.5), ("−2", -2.0)] {
            type_over(&mut window, Role::SpinButton, "Given", text);
            window.key_press(egui::Key::Enter);
            window.run();
            assert_eq!(window.state().given, number, "{text}");
            type_over(&mut window, Role::TextInput, "Maybe", text);
            assert_eq!(window.state().maybe, Some(number), "{text}");
        }
    }

    fn shown(window: &Harness<Numbers>) -> Option<String> {
        let field = window.get_by_role_and_label(Role::TextInput, "Maybe");
        field.value()
    }

    /// A shortcut opens another page while the field has the focus.
    #[test]
    fn a_text_that_is_no_number_is_not_there_after_another_page() {
        let mut window = window();
        window.state_mut().maybe = None;
        window.run();
        type_over(&mut window, Role::TextInput, "Maybe", "-");
        assert_eq!(shown(&window).as_deref(), Some("-"));
        for other_page in [true, false] {
            window.state_mut().other_page = other_page;
            // The focus is gone for good after a few passes.
            window.run_steps(5);
        }
        assert_eq!(shown(&window).as_deref().unwrap_or_default(), "");
    }

    #[test]
    fn a_text_that_is_no_number_goes_away_with_the_focus() {
        let mut window = window();
        type_over(&mut window, Role::TextInput, "Maybe", "7x");
        assert_eq!(shown(&window).as_deref(), Some("7x"));
        window.key_press(egui::Key::Enter);
        window.run();
        assert_eq!(window.state().maybe, Some(7.0));
        assert_eq!(shown(&window).as_deref(), Some("7"));
    }

    #[test]
    fn an_empty_field_is_no_value_and_half_a_number_changes_nothing() {
        assert_eq!(parse_optional(" "), Number::Empty);
        assert_eq!(parse_optional("2,5"), Number::Given(2.5));
        assert_eq!(parse_optional("-"), Number::Unfinished);
    }
}
