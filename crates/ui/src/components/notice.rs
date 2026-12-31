//! A message in the corner.

use egui::{Align2, Area, Frame, Id, Order, Rect, Sense, Shape, Stroke, WidgetInfo, vec2};
use egui_lucide::Lucide;

use super::controls::{Button, button, icon};
use crate::theme::Palette;

/// What a message is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Good,
    Bad,
}

pub struct Message<'a> {
    pub text: &'a str,
    pub mood: Mood,
    /// The label of a button that leads to more about it.
    pub details: Option<&'a str>,
    pub close: &'a str,
    /// From 1 to 0, a ring around the cross. None for one that waits to be closed.
    pub left: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Details,
    Close,
}

/// In the lower right corner of `free`.
pub fn notice(ctx: &egui::Context, free: Rect, message: &Message<'_>) -> Option<Pressed> {
    let Message {
        text,
        mood,
        details,
        close,
        left,
    } = *message;
    let p = Palette::get();
    let (picture, color) = match mood {
        Mood::Good => (Lucide::CircleCheck, p.success),
        Mood::Bad => (Lucide::CircleAlert, p.danger),
    };
    let area = Area::new(Id::unique("notice"))
        .order(Order::Foreground)
        .pivot(Align2::RIGHT_BOTTOM);
    let shown = area.fixed_pos(free.right_bottom()).show(ctx, |ui| {
        let card = Frame::popup(ui.style()).inner_margin(super::PADDING);
        card.show(ui, |ui| {
            ui.horizontal(|ui| {
                // As high as the button, so that all stands in one line.
                ui.set_min_height(28.0);
                ui.add(icon(picture, 18.0, color));
                ui.scope(|ui| {
                    ui.set_max_width((free.width() - 100.0).clamp(80.0, 340.0));
                    let said = ui.label(text);
                    ui.ctx().accesskit_node_builder(said.id, |node| {
                        node.set_live(egui::accesskit::Live::Polite);
                    });
                });
                let more = details.is_some_and(|d| button(ui, d, Button::Small).clicked());
                let (at, cross) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                cross.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, close));
                if let Some(left) = left {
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
                }
                let ink = if cross.hovered() || cross.has_focus() {
                    p.ink
                } else {
                    p.dim
                };
                icon(Lucide::X, 13.0, ink)
                    .paint_at(ui, Rect::from_center_size(at.center(), vec2(13.0, 13.0)));
                if more {
                    Some(Pressed::Details)
                } else {
                    cross.clicked().then_some(Pressed::Close)
                }
            })
            .inner
        })
        .inner
    });
    shown.inner
}
