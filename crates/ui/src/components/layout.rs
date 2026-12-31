//! Where things stand: the margin, the panels, the lines and the frames.

use egui::{Align, Frame, Layout, Rect, ScrollArea, Sense, Stroke, Ui, UiBuilder, vec2};

use super::controls::{Button, action};
use super::typography::note;
use crate::fonts::heading;
use crate::text::tr;
use crate::theme::{FRAME, HEIGHT, Palette, size};

/// The margin round every page, and between a column and the line beside it.
pub const INSET: f32 = 28.0;
/// The margin inside a frame, a row and a button of a list.
pub const PADDING: f32 = 12.0;
/// The widest that a column gets.
const WIDEST: f32 = 900.0;
/// The resting scroll bar, in points.
pub const BAR: f32 = 2.0;
/// How far the background of a row reaches into the margin.
pub(crate) const ROW: f32 = 8.0;
/// The strip beside the content that ends with the scroll bar: the bar stands in the middle of the margin.
const STRIP: f32 = f32::midpoint(INSET, BAR);

/// A thin line across the panel.
pub fn line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    let stroke = Stroke::new(1.0, Palette::get().line);
    ui.painter().hline(rect.x_range(), rect.center().y, stroke);
}

/// A page with a panel at its right side.
pub struct Panels {
    pub page: Rect,
    pub side: Rect,
}

pub fn split_panel(whole: Rect) -> Panels {
    let width = (whole.width() * 0.31).clamp(350.0, 480.0);
    let right = whole.right() - width;
    Panels {
        page: whole.with_max_x(right),
        side: whole.with_min_x(right),
    }
}

/// The page and its panel with their backgrounds. `whole` is all the room below the header.
pub fn page(ui: &Ui, whole: Rect) -> Panels {
    let panels = split_panel(whole);
    // Below the line of the header.
    let fill = panels.page.with_min_y(panels.page.top() + 1.0);
    ui.painter().rect_filled(fill, 0.0, Palette::get().page);
    side_panel(ui, panels.side);
    panels
}

/// The background of the panel at the right side.
pub fn side_panel(ui: &Ui, side: Rect) {
    let p = Palette::get();
    let fill = side.with_min_y(side.top() + 1.0);
    ui.painter().rect_filled(fill, 0.0, p.card);
    ui.painter()
        .vline(side.left(), side.y_range(), Stroke::new(1.0, p.line));
}

/// What stands in one of the two, inside its margin.
pub fn column<R>(ui: &mut Ui, side: Rect, salt: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut inside = side.shrink(INSET);
    // On a wide window a switch would stand too far from its name.
    inside.set_width(inside.width().min(WIDEST));
    let builder = UiBuilder::new().max_rect(inside).id_salt(salt);
    ui.scope_builder(builder, add).inner
}

/// The rest of a column, scrolled when it is too long. Its bar stands in the margin, not over the content.
pub fn scroll<R>(ui: &mut Ui, salt: impl egui::AsIdSalt, add: impl FnOnce(&mut Ui) -> R) -> R {
    scroll_in(
        ui,
        ScrollArea::vertical().id_salt(salt).auto_shrink(false),
        add,
    )
}

/// The same with a scroll area of its own kind. It is always as wide as the column.
pub fn scroll_in<R>(ui: &mut Ui, area: ScrollArea, add: impl FnOnce(&mut Ui) -> R) -> R {
    let room = ui.available_rect_before_wrap();
    // At the left side as well: the background of a row reaches into the margin.
    let wide = room
        .expand2(vec2(ROW, 0.0))
        .with_max_x(room.right() + STRIP);
    // The bar takes no part in the width of the column.
    let mut inside = ui.new_child(UiBuilder::new().max_rect(wide).id_salt("scroll"));
    let shown = area.show(&mut inside, |ui| {
        let content = ui
            .max_rect()
            .with_min_x(room.left())
            .with_max_x(room.right());
        ui.scope_builder(UiBuilder::new().max_rect(content), add)
            .inner
    });
    let used = shown.inner_rect.height();
    ui.advance_cursor_after_rect(room.with_max_y(room.top() + used));
    shown.inner
}

/// The line above a list, right on its first row.
pub fn list_line(ui: &Ui) {
    let room = ui.available_rect_before_wrap();
    let stroke = Stroke::new(1.0, Palette::get().line);
    ui.painter().hline(room.x_range(), room.top(), stroke);
}

/// Controls and texts side by side, all in the middle of one line.
pub fn controls<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    in_line(ui, |ui| ui.horizontal(add).inner)
}

/// The same, on as many lines as it takes.
pub fn controls_wrapped<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    in_line(ui, |ui| ui.horizontal_wrapped(add).inner)
}

/// egui centres a text in a line only when the height of the line is known.
fn in_line<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = HEIGHT;
        add(ui)
    })
    .inner
}

/// A text at the left, and what belongs to it at the right end of the line.
pub fn ends<R>(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        left(ui);
        ui.with_layout(Layout::right_to_left(Align::Center), right)
            .inner
    })
    .inner
}

/// The head of an editor: the way back, what is edited, and what can be done with it.
pub struct EditorHead<'a> {
    pub title: &'a str,
    pub note: &'a str,
}

/// True when the driver goes back. `actions` come from the right.
pub fn editor_head(ui: &mut Ui, head: &EditorHead<'_>, actions: impl FnOnce(&mut Ui)) -> bool {
    let room = ui.available_rect_before_wrap();
    let room = room.with_max_y(room.top() + 48.0);
    // The arrow stands in line with what is below it, the background of the button reaches into the margin.
    let wide = room.with_min_x(room.left() - ui.spacing().button_padding.x);
    let layout = Layout::left_to_right(Align::Center);
    let mut line_of_head = ui.new_child(UiBuilder::new().max_rect(wide).layout(layout));
    let back = {
        let ui = &mut line_of_head;
        let arrow = Some(egui_lucide::Lucide::ArrowLeft);
        let back = action(ui, arrow, tr("Back"), Button::Ghost, true).clicked();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            actions(ui);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let title = egui::RichText::new(head.title).font(heading(size::TITLE));
                let title = title.color(Palette::get().ink);
                ui.add(egui::Label::new(title).truncate());
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                note(ui, head.note);
            });
        });
        back
    };
    ui.advance_cursor_after_rect(room);
    ui.add_space(8.0);
    line(ui);
    ui.add_space(8.0);
    back
}

/// The frame round things that belong together, as wide as there is room.
pub fn frame<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    framed(ui, Palette::get().line, add)
}

/// The same with an edge that says something.
pub fn framed<R>(ui: &mut Ui, edge: egui::Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(Palette::get().card)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(FRAME)
        .inner_margin(PADDING)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}
