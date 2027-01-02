//! The controls of egui in the sizes of CabBridge, and the few that egui lacks.

use std::ops::RangeInclusive;

use egui::emath::Numeric;
use egui::{
    Align2, AsIdSalt, Color32, ComboBox, DragValue, FontId, Id, Image, IntoAtoms, Pos2, Rect,
    Response, Role, Sense, Stroke, TextEdit, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use egui_lucide::Lucide;

use crate::fonts::heading;
use crate::theme::{HEIGHT, ICON, Palette, RADIUS, size};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Button {
    #[default]
    Normal,
    Primary,
    /// It stops or deletes something.
    Danger,
    /// Without a frame until the pointer is on it.
    Ghost,
    Small,
    /// A small one that is on.
    SmallSelected,
}

impl Button {
    /// None: the colours of the style apply.
    fn colors(self) -> Option<Colors> {
        let p = Palette::get();
        match self {
            Self::Primary => Some(Colors {
                fill: p.primary,
                ink: p.on_primary,
            }),
            Self::Danger => Some(Colors {
                fill: p.danger,
                ink: p.card,
            }),
            Self::SmallSelected => Some(Colors {
                fill: p.chosen,
                ink: p.ink,
            }),
            Self::Normal | Self::Ghost | Self::Small => None,
        }
    }

    fn small(self) -> bool {
        matches!(self, Self::Small | Self::SmallSelected)
    }

    /// The colour of its text, for an icon beside it.
    pub fn ink(self) -> Color32 {
        self.colors()
            .map_or_else(|| Palette::get().ink, |colors| colors.ink)
    }
}

/// The fill of a button and the colour of its text.
struct Colors {
    fill: Color32,
    ink: Color32,
}

/// An icon to put before the text of a button: `(icon(..), "Save")`.
pub fn icon(icon: Lucide, size: f32, color: Color32) -> Image<'static> {
    icon.size(size).color(color).image()
}

pub fn button<'a>(ui: &mut Ui, label: impl IntoAtoms<'a>, kind: Button) -> Response {
    let height = if kind.small() { 28.0 } else { HEIGHT };
    sized(ui, label, kind, vec2(0.0, height))
}

/// A button as wide as there is room.
pub fn wide_button<'a>(ui: &mut Ui, label: impl IntoAtoms<'a>, kind: Button) -> Response {
    let size = vec2(ui.available_width(), HEIGHT);
    sized(ui, label, kind, size)
}

/// A button that fills a place.
pub fn button_at<'a>(
    ui: &mut Ui,
    id: impl AsIdSalt,
    place: Rect,
    label: impl IntoAtoms<'a>,
    kind: Button,
) -> Response {
    let builder = UiBuilder::new().id_salt(id).max_rect(place);
    ui.scope_builder(builder, |ui| sized(ui, label, kind, place.size()))
        .inner
}

fn sized<'a>(ui: &mut Ui, label: impl IntoAtoms<'a>, kind: Button, size: egui::Vec2) -> Response {
    ui.scope(|ui| {
        // Disabled it looks like every other button: a grey slab would still be the heaviest one.
        if let Some(Colors { fill, ink }) = kind.colors().filter(|_| ui.is_enabled()) {
            let widgets = &mut ui.visuals_mut().widgets;
            for (look, light) in [
                (&mut widgets.inactive, 1.0),
                (&mut widgets.hovered, 0.9),
                (&mut widgets.active, 0.8),
            ] {
                let fill = Palette::get().card.lerp_to_gamma(fill, light);
                (look.weak_bg_fill, look.bg_stroke.color) = (fill, fill);
                look.fg_stroke.color = ink;
            }
        }
        if kind.small() {
            ui.spacing_mut().button_padding = vec2(10.0, 4.0);
        }
        let mut button = egui::Button::new(label).min_size(size);
        if kind == Button::Ghost {
            button = button.frame_when_inactive(false);
        }
        // Its text stands in the middle, also when it is wider than it needs.
        let layout = egui::Layout::centered_and_justified(egui::Direction::LeftToRight);
        let response = if size.x > 0.0 {
            ui.allocate_ui_with_layout(size, layout, |ui| ui.add(button))
                .inner
        } else {
            ui.add(button)
        };
        focus_ring(ui, &response);
        response
    })
    .inner
}

/// Paints an icon at a place.
pub fn paint_icon(ui: &Ui, picture: Lucide, centre: Pos2, size: f32, color: Color32) {
    let rect = Rect::from_center_size(centre, vec2(size, size));
    picture
        .size(size)
        .color(color)
        .stroke_width(2.0)
        .image()
        .paint_at(ui, rect);
}

/// A button that may have an icon before its text.
pub fn action(
    ui: &mut Ui,
    picture: Option<Lucide>,
    text: &str,
    kind: Button,
    enabled: bool,
) -> Response {
    let ink = if enabled {
        kind.ink()
    } else {
        Palette::get().ink
    };
    let shown = |ui: &mut Ui| match picture {
        Some(picture) => button(ui, (icon(picture, ICON, ink), text), kind),
        None => button(ui, text, kind),
    };
    ui.add_enabled_ui(enabled, shown).inner
}

/// A button across the panel with an icon.
pub fn wide_action(ui: &mut Ui, picture: Lucide, label: &str, kind: Button) -> Response {
    wide_button(ui, (icon(picture, ICON, kind.ink()), label), kind)
}

/// A button that is only its picture. `label` says what it does, to a screen reader and under the pointer.
pub fn icon_button(ui: &mut Ui, picture: Lucide, label: &str, ink: Color32) -> Response {
    silent_icon_button(ui, picture, label, ink).on_hover_text(label)
}

/// The same, which also says its keys.
pub fn icon_button_with_keys(
    ui: &mut Ui,
    picture: Lucide,
    label: &str,
    keys: egui::KeyboardShortcut,
) -> Response {
    let button = silent_icon_button(ui, picture, label, Palette::get().ink);
    with_keys(button, label, Some(keys))
}

fn silent_icon_button(ui: &mut Ui, picture: Lucide, label: &str, ink: Color32) -> Response {
    let (rect, button) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    let enabled = ui.is_enabled();
    button.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    if button.hovered() {
        ui.painter().rect_filled(rect, RADIUS, Palette::get().hover);
    }
    let image = picture.size(ICON).color(ink).stroke_width(2.0).image();
    image.paint_at(ui, Rect::from_center_size(rect.center(), vec2(ICON, ICON)));
    focus_ring(ui, &button);
    button
}

/// Where the keyboard is, round a control that paints itself.
pub fn focus_ring(ui: &Ui, response: &Response) {
    focus_ring_at(ui, response, response.rect.expand(2.0));
}

/// The same at another place than round all of it.
pub fn focus_ring_at(ui: &Ui, response: &Response, around: Rect) {
    if response.has_focus() {
        let ring = Stroke::new(2.0, Palette::get().primary);
        ui.painter()
            .rect_stroke(around, RADIUS + 2, ring, egui::StrokeKind::Middle);
    }
}

/// Says what a control does and with which keys, if it has some, under the pointer.
pub fn with_keys(
    response: Response,
    label: &str,
    keys: Option<egui::KeyboardShortcut>,
) -> Response {
    let Some(keys) = keys.filter(|_| response.hovered()) else {
        return response.on_hover_text(label);
    };
    let keys = response.ctx.format_shortcut(&keys);
    response.on_hover_text(format!("{label} ({keys})"))
}

/// A list that folds out, for one of `options`. It takes the width there is.
pub fn dropdown<S: AsRef<str>>(
    ui: &mut Ui,
    id: impl AsIdSalt,
    chosen: &mut usize,
    options: &[S],
) -> Response {
    let shown = options.get(*chosen).map_or("", AsRef::as_ref);
    let before = *chosen;
    let mut response = dropdown_menu(ui, id, shown, |ui| {
        for (i, option) in options.iter().enumerate() {
            ui.selectable_value(chosen, i, option.as_ref());
        }
    });
    if *chosen != before {
        response.mark_changed();
    }
    response
}

/// A dropdown named for a screen reader.
pub fn named_dropdown(ui: &mut Ui, id: &str, label: &str, chosen: &mut usize, options: &[&str]) {
    let menu = dropdown(ui, id, chosen, options);
    let shown = options.get(*chosen).copied().unwrap_or_default();
    let name = format!("{label}: {shown}");
    menu.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, &name));
}

/// The same, with content of its own.
pub fn dropdown_menu(
    ui: &mut Ui,
    id: impl AsIdSalt,
    shown: &str,
    add: impl FnOnce(&mut Ui),
) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = HEIGHT;
        let combo = ComboBox::from_id_salt(id)
            .width(ui.available_width())
            .selected_text(shown)
            .truncate()
            .icon(|ui, at, _, _| {
                let chevron = icon(Lucide::ChevronDown, ICON, Palette::get().dim);
                chevron.paint_at(ui, Rect::from_center_size(at.center(), vec2(ICON, ICON)));
            });
        let menu = combo.show_ui(ui, |ui| {
            ui.spacing_mut().interact_size.y = 30.0;
            add(ui);
        });
        focus_ring(ui, &menu.response);
        named(ui, menu.response)
    })
    .inner
}

/// A value outside of the range stays until the slider is moved.
pub fn slider<T: Numeric>(
    ui: &mut Ui,
    value: &mut T,
    range: RangeInclusive<T>,
    step: f64,
) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = ui.available_width();
        let p = Palette::get();
        let v = ui.visuals_mut();
        v.selection.bg_fill = p.primary;
        v.widgets.inactive.bg_fill = p.track;
        for look in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            look.fg_stroke = Stroke::new(1.5, p.primary);
        }
        let slider = egui::Slider::new(value, range)
            .step_by(step)
            .show_value(false)
            .clamping(egui::SliderClamping::Edits);
        ui.add(slider)
    })
    .inner
}

pub fn checkbox(ui: &mut Ui, label: &str, value: &mut bool) -> Response {
    ui.scope(|ui| {
        ui.visuals_mut().widgets.inactive.bg_stroke.color = Palette::get().edge;
        ui.checkbox(value, label)
    })
    .inner
}

/// A knob in a pill, for a setting that acts at once. `label` is its name for a screen reader.
pub fn switch(ui: &mut Ui, label: &str, on: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let (now, enabled) = (*on, ui.is_enabled());
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, now, label));
    let p = Palette::get();
    let part = ui.ctx().animate_bool_responsive(response.id, now);
    let radius = rect.height() / 2.0;
    let track = p.edge.lerp_to_gamma(p.primary, part);
    ui.painter().rect_filled(rect, radius, track);
    let x = egui::lerp(rect.left() + radius..=rect.right() - radius, part);
    ui.painter()
        .circle_filled(pos2(x, rect.center().y), radius - 2.0, p.card);
    focus_ring(ui, &response);
    response
}

fn field(ui: &mut Ui, edit: TextEdit<'_>, left: i8) -> Response {
    ui.scope(|ui| {
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, Palette::get().edge);
        let edit = edit
            .margin(egui::Margin {
                left,
                right: 10,
                top: 8,
                bottom: 8,
            })
            .min_size(vec2(0.0, HEIGHT))
            .align(Align2::LEFT_CENTER)
            .desired_width(ui.available_width());
        let response = ui.add(edit);
        named(ui, response)
    })
    .inner
}

pub fn text_field(ui: &mut Ui, value: &mut String, hint: &str) -> Response {
    let edit = TextEdit::singleline(value).hint_text(hint);
    field(ui, edit, 10)
}

pub fn search_field(ui: &mut Ui, id: egui::Id, value: &mut String, hint: &str) -> Response {
    let edit = TextEdit::singleline(value).id(id).hint_text(hint);
    let response = field(ui, edit, 34);
    let (ink, enabled) = (Palette::get().dim, ui.is_enabled());
    let at = pos2(response.rect.left() + 19.0, response.rect.center().y);
    icon(Lucide::Search, ICON, ink).paint_at(ui, Rect::from_center_size(at, vec2(ICON, ICON)));
    let text = value.clone();
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::TextInput, enabled, hint);
        info.current_text_value = Some(text.clone());
        info
    });
    response
}

/// A number as people type it: also with a comma, with spaces or with the long minus that the fields show.
pub fn typed_number(text: &str) -> Option<f64> {
    let text = text.chars().filter(|c| !c.is_whitespace());
    let text = text.map(|c| match c {
        ',' => '.',
        '−' => '-',
        c => c,
    });
    let number = text.collect::<String>().parse().ok();
    number.filter(|v: &f64| v.is_finite())
}

/// A number to drag or type. One outside of the range stays until it is edited.
pub fn number_field<T: Numeric>(
    ui: &mut Ui,
    value: &mut T,
    range: RangeInclusive<T>,
    speed: f64,
) -> Response {
    ui.scope(|ui| {
        ui.visuals_mut().widgets.inactive.weak_bg_fill = Palette::get().card;
        let number = DragValue::new(value)
            .speed(speed)
            .range(range)
            .clamp_existing_to_range(false)
            .custom_parser(typed_number)
            .min_size(vec2(72.0, HEIGHT));
        let response = ui.add(number);
        named(ui, response)
    })
    .inner
}

/// One of the values to choose from, with the words for it.
#[derive(Clone, Copy)]
pub struct Choice<'a, T> {
    pub value: T,
    pub label: &'a str,
}

impl<'a, T> Choice<'a, T> {
    pub const fn new(value: T, label: &'a str) -> Self {
        Self { value, label }
    }
}

/// Tabs over the whole width, each value with its label. True when another one was chosen.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, chosen: &mut T, tabs: &[Choice<T>]) -> bool {
    let p = Palette::get();
    let before = *chosen;
    let (whole, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT + 4.0), Sense::hover());
    ui.painter().rect_filled(whole, RADIUS + 2, p.hover);
    let width = (whole.width() - 6.0) / tabs.len().max(1) as f32;
    // Tells this row from another one in the same place.
    let row = tabs.first().map(|tab| tab.label);
    for (i, Choice { value, label }) in tabs.iter().enumerate() {
        let left = whole.left() + 3.0 + i as f32 * width;
        let at = Rect::from_min_size(
            pos2(left, whole.top() + 3.0),
            vec2(width, whole.height() - 6.0),
        );
        let tab = ui.interact(at, ui.scope_id().with(("segment", i, row)), Sense::click());
        if tab.clicked() {
            *chosen = *value;
        }
        let on = *chosen == *value;
        let enabled = ui.is_enabled();
        tab.widget_info(|| WidgetInfo::selected(Role::Button, enabled, on, *label));
        if on {
            ui.painter().rect_filled(at, RADIUS, p.card);
        }
        let ink = if on || tab.hovered() { p.ink } else { p.dim };
        let font = if on {
            heading(size::BODY)
        } else {
            FontId::proportional(size::BODY)
        };
        let painter = ui.painter().with_clip_rect(at.intersect(ui.clip_rect()));
        painter.text(at.center(), Align2::CENTER_CENTER, label, font, ink);
        focus_ring(ui, &tab);
    }
    *chosen != before
}

/// Width of the label column in a form.
const COLUMN: f32 = 124.0;

/// The label of the row that is being drawn, for the controls in it.
fn row_label() -> Id {
    Id::unique("label of the row")
}

/// Takes its name from the row of the form it is in.
fn named(ui: &Ui, response: Response) -> Response {
    match ui.data(|d| d.get_temp(row_label())) {
        Some(label) => response.labelled_by(label),
        None => response,
    }
}

/// A field with the control that belongs to it at its right end. Returns what the control says.
pub fn beside<R>(ui: &mut Ui, end: impl FnOnce(&mut Ui) -> R, field: impl FnOnce(&mut Ui)) -> R {
    // From the right, so the field takes what the control leaves.
    let line = vec2(ui.available_width(), HEIGHT);
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    ui.allocate_ui_with_layout(line, layout, |ui| {
        let end = end(ui);
        field(ui);
        end
    })
    .inner
}

/// A row of a form: its name in a column, the control in the rest.
pub fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(HEIGHT);
        let name = egui::RichText::new(label).color(Palette::get().dim);
        let left = egui::Layout::left_to_right(egui::Align::Center);
        let name = ui.allocate_ui_with_layout(vec2(COLUMN, HEIGHT), left, |ui| {
            ui.set_min_size(vec2(COLUMN, HEIGHT));
            ui.add(egui::Label::new(name).truncate())
        });
        ui.data_mut(|d| d.insert_temp(row_label(), name.inner.id));
        let shown = add(ui);
        ui.data_mut(|d| d.remove::<Id>(row_label()));
        shown
    })
    .inner
}
