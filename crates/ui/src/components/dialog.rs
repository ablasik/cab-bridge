//! Windows over the page.

use egui::{Context, Frame, Id, Modal, Ui};

use super::controls::{Button, button};
use super::typography::{note, title as heading};
use crate::text::tr;

/// What a window over the page said, and whether it was closed beside it or with Escape.
pub struct Dialog<R> {
    pub inner: R,
    pub closed: bool,
}

/// A window over the page, `width` wide.
pub fn dialog<R>(ctx: &Context, id: Id, width: f32, add: impl FnOnce(&mut Ui) -> R) -> Dialog<R> {
    let frame = Frame::popup(&ctx.global_style()).inner_margin(24.0);
    let shown = Modal::new(id).frame(frame).show(ctx, |ui| {
        ui.set_width(width);
        add(ui)
    });
    Dialog {
        closed: shown.should_close(),
        inner: shown.inner,
    }
}

/// A question over the window. None as long as it is not answered. Escape is a no.
pub fn ask(ctx: &Context, title: &str, text: &str, yes: &str) -> Option<bool> {
    let id = Id::unique(("question", title));
    let shown = dialog(ctx, id, 380.0, |ui| {
        heading(ui, title, None);
        note(ui, text);
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            let agreed = button(ui, yes, Button::Primary).clicked();
            let refused = button(ui, tr("Cancel"), Button::Normal).clicked();
            agreed.then_some(true).or_else(|| refused.then_some(false))
        })
        .inner
    });
    shown.inner.or_else(|| shown.closed.then_some(false))
}
