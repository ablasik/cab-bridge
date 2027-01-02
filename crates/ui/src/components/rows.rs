//! Rows of a list and settings.

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align, Align2, Color32, FontId, Layout, Rect, Response, RichText, Role, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use egui_lucide::Lucide;

use super::controls::{focus_ring_at, paint_icon};
use super::layout::{PADDING, ROW, framed, line};
use super::typography::{note, strong};
use crate::fonts::heading;
use crate::theme::{FRAME, ICON, Palette, RADIUS, is_dark, size};

/// One line high, two lines high. A longer explanation makes a row higher.
const ONE: f32 = 48.0;
const TWO: f32 = 64.0;

/// A row of a list: every list of the window is made of it.
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub picture: Option<Lucide>,
    /// Room before the name, at least that of the icon. The icon stands in its middle.
    pub start: f32,
    pub name: &'a str,
    pub detail: Option<&'a str>,
    /// The most lines of the detail.
    pub lines: usize,
    /// Room for what stands at its end.
    pub end: f32,
    pub chosen: bool,
    /// None for a row that only shows something.
    pub sense: Option<Sense>,
}

impl<'a> Row<'a> {
    pub fn new(name: &'a str) -> Self {
        Self {
            picture: None,
            start: 0.0,
            name,
            detail: None,
            lines: 2,
            end: 0.0,
            chosen: false,
            sense: Some(Sense::click()),
        }
    }

    /// Draws it, and says where its end has room.
    pub fn show(&self, ui: &mut Ui) -> Placed {
        let p = Palette::get();
        let width = ui.available_width();
        let left = self.picture.map_or(0.0, |_| 30.0_f32).max(self.start);
        let room = (width - left - self.end).max(20.0);
        let text = |text: &str, font, ink, lines| {
            let mut job = LayoutJob::simple(text.to_owned(), font, ink, room);
            job.wrap.max_rows = lines;
            ui.painter().layout_job(job)
        };
        let name = text(self.name, heading(size::NAME), p.ink, 1);
        let font = FontId::proportional(size::NOTE);
        let detail = self.detail.map(|d| text(d, font, p.dim, self.lines));
        let written = name.size().y + detail.as_ref().map_or(0.0, |d| d.size().y + 1.0);
        // A control at the end needs the room of two lines, and the settings stay equally high.
        let least = if detail.is_some() || self.end > CONTROL {
            TWO
        } else {
            ONE
        };
        let height = least.max(written + 2.0 * PADDING);

        // The rows touch each other, whatever the distance is between other things.
        let gap = ui.spacing().item_spacing.y;
        let (id, place) = ui.allocate_space(vec2(width, height - gap));
        let rect = Rect::from_min_size(place.min, vec2(width, height));
        let response = ui.interact(rect, id, self.sense.unwrap_or_else(Sense::hover));
        let role = if self.sense.is_some() {
            Role::Button
        } else {
            Role::Label
        };
        let enabled = ui.is_enabled();
        response.widget_info(|| {
            if self.chosen {
                WidgetInfo::selected(role, enabled, true, self.name)
            } else {
                WidgetInfo::labeled(role, enabled, self.name)
            }
        });
        if self.sense.is_some() {
            row_back(ui, rect, &response, self.chosen);
        }
        ui.painter()
            .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, p.line));
        let middle = rect.center().y;
        if let Some(picture) = self.picture {
            let at = pos2(rect.left() + 9.0_f32.max(self.start / 2.0 - 6.0), middle);
            paint_icon(ui, picture, at, 18.0, p.dim);
        }
        let mut at = pos2(rect.left() + left, middle - written / 2.0);
        let below = name.size().y + 1.0;
        ui.painter().galley(at, name, p.ink);
        if let Some(detail) = detail {
            at.y += below;
            ui.painter().galley(at, detail, p.dim);
        }
        Placed {
            response,
            end: rect.with_min_x(rect.right() - self.end),
        }
    }
}

/// A row that was drawn.
pub struct Placed {
    pub response: Response,
    /// Where its end has room, in the whole height of the row.
    pub end: Rect,
}

/// Behind a row under the pointer, and behind the chosen one. It reaches into the margin, so that the text of every row
/// stands in line with what is above and below the list.
pub fn row_back(ui: &Ui, rect: Rect, row: &Response, chosen: bool) {
    let p = Palette::get();
    let whole = rect.expand2(vec2(ROW, 0.0));
    let fill = if chosen {
        p.chosen
    } else if row.hovered() || row.has_focus() {
        p.hover
    } else {
        return;
    };
    ui.painter().rect_filled(whole, RADIUS, fill);
    focus_ring_at(ui, row, whole.shrink(2.0));
}

/// A word at the end of a row, with an icon before it.
pub struct Value<'a> {
    pub text: &'a str,
    pub picture: Option<Lucide>,
    pub color: Color32,
}

/// A row that leads somewhere.
pub fn link_row(ui: &mut Ui, row: &Row<'_>, value: Option<&Value<'_>>) -> Response {
    let font = heading(size::BODY);
    let text = value.map(|v| {
        let text = v.text.to_owned();
        ui.painter().layout_no_wrap(text, font, v.color)
    });
    let wide = text.as_ref().map_or(0.0, |t| t.size().x + 12.0);
    let icon = value.and_then(|v| v.picture).map_or(0.0, |_| 22.0);
    let Placed { response, end } = Row {
        end: ICON + 8.0 + wide + icon,
        ..*row
    }
    .show(ui);
    let y = end.center().y;
    let arrow = pos2(end.right() - ICON / 2.0, y);
    paint_icon(ui, Lucide::ChevronRight, arrow, ICON, Palette::get().dim);
    if let (Some(value), Some(text)) = (value, text) {
        let left = end.right() - ICON - 8.0 - text.size().x;
        let at = pos2(left, y - text.size().y / 2.0);
        ui.painter().galley(at, text, value.color);
        if let Some(picture) = value.picture {
            paint_icon(ui, picture, pos2(left - 12.0, y), ICON, value.color);
        }
    }
    response
}

/// A row to choose, with a quiet word at its end.
pub fn choice_row(ui: &mut Ui, row: &Row<'_>, word: &str) -> Response {
    let dim = Palette::get().dim;
    let font = FontId::proportional(size::NOTE);
    let mut job = LayoutJob::simple_singleline(word.to_owned(), font, dim);
    job.wrap = TextWrapping::truncate_at_width(ui.available_width() * 0.45);
    let word = ui.painter().layout_job(job);
    let end = word.size().x + 8.0;
    let Placed { response, end } = Row { end, ..*row }.show(ui);
    let at = pos2(
        end.right() - word.size().x,
        end.center().y - word.size().y / 2.0,
    );
    ui.painter().galley(at, word, dim);
    response
}

/// A row that shows more below it when it is clicked. `id` keeps whether it is open.
pub fn folding_row<R>(
    ui: &mut Ui,
    id: egui::Id,
    title: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let mut open = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    let row = Row {
        end: ICON,
        ..Row::new(title)
    };
    let Placed { response, end } = row.show(ui);
    if response.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, open, title));
    let arrow = if open {
        Lucide::ChevronUp
    } else {
        Lucide::ChevronDown
    };
    let at = pos2(end.right() - ICON / 2.0, end.center().y);
    paint_icon(ui, arrow, at, ICON, Palette::get().dim);
    open.then(|| add(ui))
}

/// A row that leads somewhere, with an optional detail below its name and a value at its end.
pub fn jump(
    ui: &mut Ui,
    picture: Lucide,
    label: &str,
    detail: Option<&str>,
    value: Option<&str>,
) -> Response {
    let row = Row {
        picture: Some(picture),
        detail,
        ..Row::new(label)
    };
    let color = Palette::get().warning;
    let value = value.map(|text| Value {
        text,
        picture: None,
        color,
    });
    link_row(ui, &row, value.as_ref())
}

/// A bar that is filled from 0 to 1.
pub fn bar(ui: &mut Ui, part: f32) -> Rect {
    let p = Palette::get();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, p.track);
    let mut full = rect;
    full.set_width(rect.width() * part.clamp(0.0, 1.0));
    ui.painter().rect_filled(full, 3.0, p.live);
    // Amber is as light as the bar behind it in the light theme.
    if !is_dark() && full.width() > 0.0 {
        let edge = Stroke::new(1.0, p.warning);
        ui.painter()
            .rect_stroke(full, 3.0, edge, StrokeKind::Inside);
    }
    rect
}

/// The head of one setting: its name, and what it means.
pub struct Setting<'a> {
    /// The first one needs no line above it.
    pub first: bool,
    pub title: &'a str,
    pub hint: Option<&'a str>,
}

/// One setting: its name with something at the end of the line, what it means, its control.
pub fn setting<R>(
    ui: &mut Ui,
    head: &Setting<'_>,
    aside: impl FnOnce(&mut Ui),
    add: impl FnOnce(&mut Ui, egui::Id) -> R,
) -> R {
    let &Setting { first, title, hint } = head;
    if !first {
        ui.add_space(16.0);
        line(ui);
    }
    ui.add_space(12.0);
    let id = ui
        .horizontal(|ui| {
            let text = RichText::new(title).font(heading(size::NAME));
            let id = ui.label(text.color(Palette::get().ink)).id;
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

/// Something is wrong with the lever.
pub fn fault(ui: &mut Ui, title: &str) {
    let p = Palette::get();
    alert(ui, p.danger, p.danger, title, None);
}

/// Something is missing, with an explanation below its title.
pub fn warning(ui: &mut Ui, title: &str, text: &str) {
    let p = Palette::get();
    alert(ui, p.ink, p.line, title, Some(text));
}

fn alert(ui: &mut Ui, color: Color32, edge: Color32, title: &str, text: Option<&str>) {
    ui.add_space(12.0);
    framed(ui, edge, |ui| {
        ui.horizontal_top(|ui| {
            let (at, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            paint_icon(ui, Lucide::TriangleAlert, at.center(), ICON, color);
            ui.vertical(|ui| {
                ui.label(strong(title).color(color));
                if let Some(text) = text {
                    note(ui, text);
                }
            });
        });
    });
}

/// Room for the control at the right of a row.
const CONTROL: f32 = 176.0;

/// A setting of a list: what it is on the left, its control on the right.
pub fn setting_row(
    ui: &mut Ui,
    picture: Option<Lucide>,
    title: &str,
    hint: Option<&str>,
    add: impl FnOnce(&mut Ui),
) {
    let row = Row {
        picture,
        detail: hint,
        end: CONTROL + 16.0,
        sense: None,
        ..Row::new(title)
    };
    let end = row.show(ui).end;
    let place = end.with_min_x(end.right() - CONTROL);
    let layout = Layout::right_to_left(Align::Center);
    // Inside the row, which has its place already.
    add(&mut ui.new_child(UiBuilder::new().max_rect(place).layout(layout)));
}

/// A name with its count.
pub fn count_row(ui: &mut Ui, label: &str, count: impl std::fmt::Display) {
    let name = format!("{label}: {count}");
    let row = Row {
        end: 110.0,
        sense: None,
        ..Row::new(label)
    };
    let Placed { response, end } = row.show(ui);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
    ui.painter().text(
        end.right_center(),
        Align2::RIGHT_CENTER,
        count,
        FontId::proportional(size::NAME),
        Palette::get().ink,
    );
}

/// A name with a border. True when it was clicked.
pub fn tag(ui: &Ui, centre: egui::Pos2, name: &str, value: &str) -> bool {
    let p = Palette::get();
    let painter = ui.painter();
    let name_text = painter.layout_no_wrap(name.into(), heading(size::BODY), p.ink);
    let value_text = painter.layout_no_wrap(value.into(), FontId::proportional(size::BODY), p.dim);
    let gap = if value.is_empty() { 0.0 } else { 8.0 };
    let wide = name_text.size().x + gap + value_text.size().x;
    let rect = Rect::from_center_size(centre, vec2(wide + 24.0, 34.0));
    let button = ui.interact(rect, ui.scope_id().with(("tag", name)), Sense::click());
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let lit = button.hovered() || button.has_focus();
    let edge = Stroke::new(1.0, if lit { p.primary } else { p.line });
    painter.rect(rect, FRAME, p.card, edge, StrokeKind::Inside);
    let at = pos2(rect.left() + 12.0, centre.y - name_text.size().y / 2.0);
    let after = at + vec2(name_text.size().x + gap, 0.0);
    let ink = if lit { p.primary } else { p.ink };
    painter.galley_with_override_text_color(at, name_text, ink);
    painter.galley(after, value_text, p.dim);
    button.clicked()
}
