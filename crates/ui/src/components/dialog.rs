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
    ask_as(ctx, title, text, yes, Button::Primary)
}

/// The same before something is lost.
pub fn ask_danger(ctx: &Context, title: &str, text: &str, yes: &str) -> Option<bool> {
    ask_as(ctx, title, text, yes, Button::Danger)
}

fn ask_as(ctx: &Context, title: &str, text: &str, yes: &str, kind: Button) -> Option<bool> {
    question(ctx, title, text, false, |ui| {
        let agreed = button(ui, yes, kind).clicked();
        let refused = button(ui, tr("Cancel"), Button::Normal).clicked();
        agreed.then_some(true).or_else(|| refused.then_some(false))
    })
}

/// What happens to unsaved changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsaved {
    Save,
    Discard,
    /// Nothing is lost, and nothing goes on.
    Stay,
}

/// The question before unsaved changes would get lost. None as long as it is not answered. Escape stays.
pub fn ask_unsaved(ctx: &Context, title: &str, text: &str) -> Option<Unsaved> {
    question(ctx, title, text, Unsaved::Stay, |ui| {
        let mut answer = None;
        for (label, kind, meant) in [
            (tr("Save"), Button::Primary, Unsaved::Save),
            (tr("Discard"), Button::Normal, Unsaved::Discard),
            (tr("Cancel"), Button::Normal, Unsaved::Stay),
        ] {
            let button = button(ui, label, kind);
            // Enter saves, as in every other program.
            if kind == Button::Primary && ui.memory(|m| m.focused().is_none()) {
                button.request_focus();
            }
            if button.clicked() {
                answer = Some(meant);
            }
        }
        answer
    })
}

/// `closed` is the answer of Escape and of a click beside the window.
fn question<R>(
    ctx: &Context,
    title: &str,
    text: &str,
    closed: R,
    buttons: impl FnOnce(&mut Ui) -> Option<R>,
) -> Option<R> {
    let id = Id::unique(("question", title));
    let shown = dialog(ctx, id, 380.0, |ui| {
        heading(ui, title, None);
        note(ui, text);
        ui.add_space(16.0);
        ui.horizontal(buttons).inner
    });
    shown.inner.or_else(|| shown.closed.then_some(closed))
}
