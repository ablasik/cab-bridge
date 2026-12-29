//! Small pieces that several pages draw, on top of the controls of the UI kit.

use dragon_bridge_scene::Side;
use dragon_bridge_ui as kit;
use egui::{
    Align2, Color32, FontId, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, pos2, vec2,
};
use egui_lucide::Lucide;

use crate::i18n::tr;
use dragon_bridge_ui::Palette;

pub use dragon_bridge_ui::heading;

pub fn icon(ui: &Ui, icon: Lucide, centre: Pos2, size: f32, color: Color32) {
    let rect = Rect::from_center_size(centre, vec2(size, size));
    icon.size(size)
        .color(color)
        .stroke_width(2.0)
        .image()
        .paint_at(ui, rect);
}

/// The title of a panel.
pub fn title(ui: &mut Ui, text: impl Into<String>) {
    ui.label(
        RichText::new(text)
            .font(heading(22.0))
            .color(Palette::get().ink),
    );
}

/// The title of a part of a panel, with some space above.
pub fn subtitle(ui: &mut Ui, text: impl Into<String>) {
    ui.add_space(18.0);
    ui.label(
        RichText::new(text)
            .font(heading(15.0))
            .color(Palette::get().ink),
    );
    ui.add_space(4.0);
}

/// Quiet explaining text.
pub fn note(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).size(13.0).color(Palette::get().dim));
}

/// A small spaced heading in capitals.
pub fn eyebrow(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .size(11.0)
            .extra_letter_spacing(1.4)
            .color(Palette::get().dim),
    );
}

/// A row that leads somewhere, with an optional detail below its name and a value at its end.
pub fn jump(
    ui: &mut Ui,
    picture: Lucide,
    label: &str,
    detail: Option<&str>,
    value: Option<&str>,
) -> Response {
    let p = Palette::get();
    let height = if detail.is_some() { 66.0 } else { 54.0 };
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if row.hovered() || row.has_focus() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, p.line));
    let y = rect.center().y;
    let x = rect.left() + 47.0;
    icon(ui, picture, pos2(rect.left() + 25.0, y), 18.0, p.dim);
    let up = if detail.is_some() { 10.0 } else { 0.0 };
    ui.painter().text(
        pos2(x, y - up),
        Align2::LEFT_CENTER,
        label,
        heading(15.0),
        p.ink,
    );
    if let Some(detail) = detail {
        ui.painter().text(
            pos2(x, y + up),
            Align2::LEFT_CENTER,
            detail,
            FontId::proportional(13.0),
            p.dim,
        );
    }
    icon(
        ui,
        Lucide::ChevronRight,
        pos2(rect.right() - 24.0, y),
        15.0,
        p.dim,
    );
    if let Some(value) = value {
        ui.painter().text(
            pos2(rect.right() - 44.0, y),
            Align2::RIGHT_CENTER,
            value,
            heading(14.0),
            p.warning,
        );
    }
    row
}

/// A bar that is filled from 0 to 1.
pub fn bar(ui: &mut Ui, part: f32) -> Rect {
    let p = Palette::get();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, p.track);
    let mut full = rect;
    full.set_width(rect.width() * part.clamp(0.0, 1.0));
    ui.painter().rect_filled(full, 3.0, p.live);
    rect
}

/// What the window calls the levers of the desk.
pub fn side_name(side: Side) -> &'static str {
    match side {
        Side::Drive => tr("Left lever"),
        Side::Brake => tr("Right lever"),
    }
}

/// How one vehicle of a list is marked.
#[derive(Clone, Copy)]
pub struct Marks {
    pub chosen: bool,
    /// The one that drives.
    pub active: bool,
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

/// Whether unsaved changes may get lost. None as long as it is not answered.
pub fn ask_to_discard(ctx: &egui::Context) -> Option<bool> {
    let text = tr("You have unsaved changes. Discard them?");
    ask(ctx, tr("Unsaved changes"), text, tr("Discard"))
}

/// A question over the window. None as long as it is not answered. Escape is a no.
pub fn ask(ctx: &egui::Context, title: &str, text: &str, yes: &str) -> Option<bool> {
    let shown = egui::Modal::new(egui::Id::unique(("question", title))).show(ctx, |ui| {
        ui.set_width(380.0);
        self::title(ui, title);
        note(ui, text);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let agreed = kit::button(ui, yes, kit::Button::Primary).clicked();
            let refused = kit::button(ui, tr("Cancel"), kit::Button::Normal).clicked();
            agreed.then_some(true).or_else(|| refused.then_some(false))
        })
        .inner
    });
    shown
        .inner
        .or_else(|| shown.should_close().then_some(false))
}
