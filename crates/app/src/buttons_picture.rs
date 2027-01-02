//! The buttons that the 3D desk does not have.

use std::collections::BTreeSet;

use cab_bridge::models::MAX_BUTTONS;
use egui::{
    Button, Rect, Stroke, StrokeKind, UiBuilder, pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};

use crate::desk_buttons::{DESK_BUTTONS, EMERGENCY_BUTTON, name_of};
use crate::i18n::tr;
use crate::number::byte;
use crate::page::Cx;
use crate::twin;
use cab_bridge_ui::Palette;
use cab_bridge_ui::heading;

const INSET: f32 = cab_bridge_ui::INSET;
/// The window draws the name of the vehicle above and the parts of the desk below.
const HEAD: f32 = 108.0;
const DOCK: f32 = 92.0;
const EXTRA: f32 = 160.0;
const GAP: f32 = 8.0;
const CARD: f32 = 54.0;
const TITLE: f32 = 34.0;

pub struct Buttons {
    pub desk: bool,
    /// The chosen button.
    pub index: Option<u8>,
    /// Buttons that the 3D desk does not have: contacts of other modules, or the whole button panel.
    pub others: Vec<u8>,
}

impl Buttons {
    pub fn of(cx: &Cx<'_>) -> Self {
        let desk = twin::is_desk(cx.v);
        let on_desk = |i: u8| desk && DESK_BUTTONS.iter().any(|b| b.index == i);
        let profile = cx.draft.profile(cx.v);
        // A contact without a function shows up when it is pressed, and stays while it is selected.
        let mut others: BTreeSet<u8> = profile
            .iter()
            .flat_map(|p| p.buttons.iter().map(|b| b.index))
            .filter(|&i| !(desk && i == EMERGENCY_BUTTON))
            .collect();
        if cx.v.port.is_some() && cx.v.receiving() {
            others.extend((0..byte(MAX_BUTTONS)).filter(|&i| {
                cx.v.controller.is_button_pressed(i) && !(desk && i == EMERGENCY_BUTTON)
            }));
        }
        others.extend(cx.nav.button);
        others.retain(|&i| !on_desk(i));
        let others: Vec<u8> = others.into_iter().collect();
        Self {
            desk,
            index: cx.nav.button.or_else(|| others.first().copied()),
            others,
        }
    }
}

/// Shows the buttons that the 3D desk does not have, below it. Returns the space for the desk, None when there is none.
pub fn show(ui: &mut egui::Ui, cx: &mut Cx<'_>, chosen: &Buttons) -> Option<Rect> {
    let whole = ui.max_rect();
    if chosen.desk && chosen.others.is_empty() {
        return Some(whole);
    }
    let mut free = Rect::from_min_max(
        pos2(whole.left() + INSET, whole.top() + HEAD),
        pos2(whole.right() - INSET, whole.bottom() - DOCK),
    );
    let desk = chosen.desk.then(|| {
        // As high as the cards need, the desk gets the rest.
        let rows = chosen.others.len().div_ceil(columns(free.width()));
        let cards = EXTRA.min(TITLE + rows as f32 * (CARD + GAP));
        free.set_top(free.bottom() - cards);
        whole.with_max_y(free.top() - GAP)
    });
    let below = desk.map_or(whole, |desk| whole.with_min_y(desk.bottom()));
    let floor = Palette::get().floor;
    ui.painter().rect_filled(below, 0.0, floor);
    ui.scope_builder(UiBuilder::new().max_rect(free), |ui| {
        // The scroll bar stands in the margin.
        ui.set_clip_rect(free.expand2(vec2(cab_bridge_ui::INSET, 0.0)));
        cab_bridge_ui::scroll(ui, "other-buttons", |ui| others(ui, cx, chosen));
    });
    desk
}

/// How many cards fit beside each other.
fn columns(width: f32) -> usize {
    crate::number::index(((width + GAP) / (176.0 + GAP)).into()).max(1)
}

fn others(ui: &mut egui::Ui, cx: &mut Cx<'_>, chosen: &Buttons) {
    let p = Palette::get();
    cab_bridge_ui::subtitle(
        ui,
        tr(if chosen.desk {
            "On other modules"
        } else {
            "Buttons"
        }),
    );
    ui.add_space(GAP);
    let space = ui.available_width();
    let count = columns(space) as f32;
    let width = ((space - GAP * (count - 1.0)) / count).floor();
    let profile = cx.draft.profile(cx.v);
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        ui.spacing_mut().button_padding = vec2(14.0, 9.0);
        for &i in &chosen.others {
            let function = profile.and_then(|p| p.buttons.iter().find(|b| b.index == i));
            let function = function.map_or_else(|| tr("Not used"), |b| &b.name);
            let below = name_of(i, chosen.desk);
            let on = chosen.index == Some(i);
            let heard = cx.v.port.is_some() && cx.v.receiving();
            let held = heard && cx.v.controller.is_button_pressed(i);
            // Dark ink on the amber of a pressed button, in both themes.
            let ink = if held { p.on_live } else { p.ink };
            let font = heading(cab_bridge_ui::size::BODY);
            let mut name = LayoutJob::simple_singleline(function.to_owned(), font.clone(), ink);
            name.wrap = TextWrapping::truncate_at_width(width - 28.0);
            let row = ui.painter().layout_job(name).rows.first().cloned();
            let short: String = row.iter().flat_map(|r| &r.glyphs).map(|g| g.chr).collect();
            let mut job = LayoutJob::default();
            job.append(&short, 0.0, egui::TextFormat::simple(font, ink));
            let small = egui::TextFormat::simple(
                egui::FontId::proportional(cab_bridge_ui::size::NOTE),
                ink.gamma_multiply(0.75),
            );
            job.append(&format!("\n{below}"), 0.0, small);
            let fill = if held {
                p.live
            } else if on {
                p.primary.gamma_multiply(0.22)
            } else {
                p.card
            };
            let card = ui.add(
                Button::new(job)
                    .right_text("")
                    .wrap_mode(egui::TextWrapMode::Extend)
                    .fill(fill)
                    .stroke(Stroke::new(1.0, if on { p.primary } else { p.line }))
                    .corner_radius(cab_bridge_ui::FRAME)
                    .min_size(vec2(width, CARD)),
            );
            let label = format!("{function}, {below}");
            card.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
            if card.has_focus() {
                let stroke = Stroke::new(2.0, p.primary);
                ui.painter().rect_stroke(
                    card.rect,
                    cab_bridge_ui::FRAME,
                    stroke,
                    StrokeKind::Outside,
                );
            }
            if card.clicked() {
                clicked = Some(i);
            }
        }
    });
    if clicked.is_some() {
        cx.nav.button = clicked;
    }
}
