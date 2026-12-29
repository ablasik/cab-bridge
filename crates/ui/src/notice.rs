//! A message in the corner that goes away by itself.

use egui::{Align2, Area, Frame, Id, Order, Rect, Sense, Shape, Stroke, WidgetInfo, vec2};
use egui_lucide::Lucide;

use crate::controls::icon;
use crate::theme::Palette;

/// What a message is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Good,
    Bad,
}

/// In the lower right corner of `free`. `left` runs from 1 to 0 as a ring around the cross. True when it was closed.
pub fn notice(
    ctx: &egui::Context,
    free: Rect,
    text: &str,
    mood: Mood,
    close: &str,
    left: f32,
) -> bool {
    let p = Palette::get();
    let (picture, color) = match mood {
        Mood::Good => (Lucide::CircleCheck, p.success),
        Mood::Bad => (Lucide::CircleAlert, p.danger),
    };
    let area = Area::new(Id::unique("notice"))
        .order(Order::Foreground)
        .pivot(Align2::RIGHT_BOTTOM);
    let shown = area.fixed_pos(free.right_bottom()).show(ctx, |ui| {
        let card = Frame::popup(ui.style()).inner_margin(12.0);
        card.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(icon(picture, 18.0, color));
                ui.scope(|ui| {
                    ui.set_max_width((free.width() - 100.0).clamp(80.0, 340.0));
                    ui.label(text);
                });
                let (at, cross) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                cross.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, close));
                let turn = std::f32::consts::TAU * left.clamp(0.0, 1.0);
                let ring = (0..=32).map(|i| {
                    at.center()
                        + 11.0
                            * egui::Vec2::angled(
                                turn * i as f32 / 32.0 - std::f32::consts::FRAC_PI_2,
                            )
                });
                ui.painter()
                    .add(Shape::line(ring.collect(), Stroke::new(1.5, p.edge)));
                let ink = if cross.hovered() || cross.has_focus() {
                    p.ink
                } else {
                    p.dim
                };
                icon(Lucide::X, 13.0, ink)
                    .paint_at(ui, Rect::from_center_size(at.center(), vec2(13.0, 13.0)));
                cross.clicked()
            })
            .inner
        })
        .inner
    });
    shown.inner
}
