//! The panel of the desk from above and the buttons that are not in it.

use std::collections::BTreeSet;

use egui::{
    Button, Color32, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};

use crate::desk_buttons::{DESK_BUTTONS, EMERGENCY_BUTTON, name_of};
use crate::i18n::tr;
use crate::page::Cx;
use crate::twin;
use crate::widgets::heading;
use dragon_bridge_ui::Palette;

const INSET: f32 = 24.0;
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
    /// Buttons that are not in the picture: contacts of other modules, or the whole button panel.
    pub others: Vec<u8>,
}

impl Buttons {
    pub fn of(cx: &Cx<'_>) -> Self {
        let desk = twin::is_desk(cx.v);
        let in_picture = |i: u8| desk && DESK_BUTTONS.iter().any(|b| b.0 == i);
        let profile = cx.draft.profile(cx.v);
        // A contact without a function shows up when it is pressed, and stays while it is selected.
        let mut others: BTreeSet<u8> = profile
            .iter()
            .flat_map(|p| p.buttons.iter().map(|b| b.index))
            .filter(|&i| !(desk && i == EMERGENCY_BUTTON))
            .collect();
        if cx.v.port.is_some() {
            others.extend((0..64).filter(|&i| {
                cx.v.controller.is_button_pressed(i) && !(desk && i == EMERGENCY_BUTTON)
            }));
        }
        others.extend(cx.nav.button);
        others.retain(|&i| !in_picture(i));
        let others: Vec<u8> = others.into_iter().collect();
        Self {
            desk,
            index: cx.nav.button.or_else(|| others.first().copied()),
            others,
        }
    }
}

fn rgb(hex: u32) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

pub fn show(ui: &mut egui::Ui, cx: &mut Cx<'_>, chosen: &Buttons) {
    let whole = ui.max_rect();
    let floor = rgb(Palette::get().floor);
    ui.painter().rect_filled(whole, 0.0, floor);
    let free = Rect::from_min_max(
        pos2(whole.left() + INSET, whole.top() + HEAD),
        pos2(whole.right() - INSET, whole.bottom() - DOCK),
    );
    let mut below = free;
    if chosen.desk {
        // As high as the cards need, the picture gets the rest.
        let rows = chosen.others.len().div_ceil(columns(free.width()));
        let extra = if rows == 0 {
            0.0
        } else {
            EXTRA.min(TITLE + rows as f32 * (CARD + GAP))
        };
        let (picture, rest) = free.split_top_bottom_at_y(free.bottom() - extra);
        panel(ui, cx, chosen.index, picture, floor);
        below = rest;
    }
    if !chosen.desk || !chosen.others.is_empty() {
        ui.scope_builder(UiBuilder::new().max_rect(below), |ui| {
            ui.set_clip_rect(below);
            egui::ScrollArea::vertical()
                .id_salt("other-buttons")
                .auto_shrink(false)
                .show(ui, |ui| others(ui, cx, chosen));
        });
    }
}

/// The desk from above. Buttons light up like the real ones.
fn panel(ui: &mut egui::Ui, cx: &mut Cx<'_>, selected: Option<u8>, area: Rect, floor: Color32) {
    let p = Palette::get();
    let width = area.width().min(area.height() * 1.6);
    let rect = Rect::from_center_size(area.center(), vec2(width, width / 1.6));
    egui::Image::new(egui::include_image!("../assets/panel.webp")).paint_at(ui, rect);
    ui.interact(rect, ui.scope_id().with("panel"), Sense::hover())
        .widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Image, true, tr("Buttons of the desk"))
        });
    // The picture ends in the middle of the desk: let it run into the background.
    let mut fade = egui::Mesh::default();
    let top = rect.bottom() - rect.height() * 0.12;
    for (y, color) in [(top, Color32::TRANSPARENT), (rect.bottom(), floor)] {
        fade.colored_vertex(pos2(rect.left(), y), color);
        fade.colored_vertex(pos2(rect.right(), y), color);
    }
    fade.add_triangle(0, 1, 2);
    fade.add_triangle(1, 2, 3);
    ui.painter().add(fade);

    let profile = cx.draft.profile(cx.v);
    let mut clicked = None;
    for (index, name, x, y) in DESK_BUTTONS {
        let centre = rect.min + vec2(x / 100.0 * width, y / 100.0 * rect.height());
        let radius = width * 0.028;
        let at = Rect::from_center_size(centre, vec2(2.0 * radius, 2.0 * radius));
        let button = ui.interact(at, ui.scope_id().with(("desk", index)), Sense::click());
        let on = selected == Some(index);
        button.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tr(name)));
        let ring = |radius: f32, width: f32, color: Color32| {
            ui.painter()
                .circle_stroke(centre, radius, Stroke::new(width, color));
        };
        if cx.v.port.is_some() && cx.v.controller.is_button_pressed(index) {
            ui.painter()
                .circle_filled(centre, radius, Color32::from_white_alpha(90));
        }
        let lamp = profile.and_then(|p| {
            p.leds.iter().find(|l| {
                l.button == Some(index) && cx.v.simulator.lamps.get(&l.mqtt_topic) == Some(&true)
            })
        });
        if let Some(lamp) = lamp {
            let color = rgb(twin::color(&lamp.color));
            ring(radius * 0.7, 9.0, color.gamma_multiply(0.3));
            ring(radius * 0.7, 4.0, color);
        }
        if on {
            ring(radius + 2.0, 4.0, p.live);
        } else if button.has_focus() {
            ring(radius + 1.5, 3.0, p.primary);
        } else if button.hovered() {
            ring(radius + 1.5, 3.0, Color32::from_white_alpha(166));
        }
        if button.clicked() {
            clicked = Some(index);
        }
    }
    if clicked.is_some() {
        cx.nav.button = clicked;
    }
}

/// How many cards fit beside each other.
fn columns(width: f32) -> usize {
    crate::number::index(((width + GAP) / (176.0 + GAP)).into()).max(1)
}

fn others(ui: &mut egui::Ui, cx: &mut Cx<'_>, chosen: &Buttons) {
    let p = Palette::get();
    let (title, size) = if chosen.desk {
        (tr("On other modules"), 15.0)
    } else {
        (tr("Buttons"), 26.0)
    };
    ui.label(RichText::new(title).font(heading(size)).color(p.ink));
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
            let function = function.map_or(tr("Not used"), |b| &b.name);
            let below = name_of(i, chosen.desk);
            let on = chosen.index == Some(i);
            let held = cx.v.port.is_some() && cx.v.controller.is_button_pressed(i);
            // Dark ink on the amber of a pressed button, in both themes.
            let ink = if held {
                Color32::from_rgb(0x19, 0x21, 0x33)
            } else {
                p.ink
            };
            let font = heading(14.0);
            let mut name = LayoutJob::simple_singleline(function.to_owned(), font.clone(), ink);
            name.wrap = TextWrapping::truncate_at_width(width - 28.0);
            let row = ui.painter().layout_job(name).rows.first().cloned();
            let short: String = row.iter().flat_map(|r| &r.glyphs).map(|g| g.chr).collect();
            let mut job = LayoutJob::default();
            job.append(&short, 0.0, egui::TextFormat::simple(font, ink));
            let small = egui::TextFormat::simple(
                egui::FontId::proportional(13.0),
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
                    .corner_radius(8.0)
                    .min_size(vec2(width, CARD)),
            );
            let label = format!("{function}, {below}");
            card.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
            if card.has_focus() {
                let stroke = Stroke::new(2.0, p.primary);
                ui.painter()
                    .rect_stroke(card.rect, 8.0, stroke, StrokeKind::Outside);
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
