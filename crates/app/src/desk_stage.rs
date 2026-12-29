//! What lies over the picture of the desk: the names of its parts and the choice of the camera. And the flat picture
//! that can take its place.

use dragon_bridge_scene::{Pose, Shot};
use egui::{Color32, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use crate::desk_page::{Entry, go};
use crate::i18n::tr;
use crate::page::{Cx, Page};
use crate::twin;
use crate::widgets::{heading, jump};
use dragon_bridge_ui::{self as kit, Palette};

/// Radius of a lever, from its axle to the grip, in millimetres.
const GRIP: f32 = 114.0;

/// Places on the photo, in percent.
const DRIVE: (f32, f32) = (20.0, 18.5);
const BRAKE: (f32, f32) = (68.0, 7.5);
const SCREEN: (f32, f32) = (42.0, 9.0);
const BUTTONS: (f32, f32) = (49.5, 57.0);

/// A name with a border. True when it was clicked.
fn tag(ui: &Ui, centre: egui::Pos2, name: &str, value: &str) -> bool {
    let p = Palette::get();
    let painter = ui.painter();
    let name_text = painter.layout_no_wrap(name.into(), heading(13.0), p.ink);
    let value_text = painter.layout_no_wrap(value.into(), egui::FontId::proportional(13.0), p.dim);
    let gap = if value.is_empty() { 0.0 } else { 8.0 };
    let wide = name_text.size().x + gap + value_text.size().x;
    let rect = Rect::from_center_size(centre, vec2(wide + 24.0, 34.0));
    let button = ui.interact(rect, ui.scope_id().with(("tag", name)), Sense::click());
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let lit = button.hovered() || button.has_focus();
    let edge = Stroke::new(1.0, if lit { p.primary } else { p.line });
    painter.rect(rect, 8.0, p.card, edge, StrokeKind::Inside);
    let at = pos2(rect.left() + 12.0, centre.y - name_text.size().y / 2.0);
    let after = at + vec2(name_text.size().x + gap, 0.0);
    let ink = if lit { p.primary } else { p.ink };
    painter.galley_with_override_text_color(at, name_text, ink);
    painter.galley(after, value_text, p.dim);
    button.clicked()
}

/// The names of the parts on the whole desk, each on a stem that ends at its part.
pub fn labels(ui: &mut Ui, cx: &mut Cx<'_>, stage: Rect, pose: &Pose, levers: [usize; 2]) {
    let lever = |side: usize| {
        let (sin, cos) = pose.levers[side].to_radians().sin_cos();
        [side as f32 * 251.0, GRIP * cos, 16.0 + GRIP * sin]
    };
    let small = stage.height() < 560.0;
    let (up, down) = if small { (24.0, 55.0) } else { (48.0, 90.0) };
    for (i, (name, point)) in [
        (tr("Drive lever"), lever(0)),
        (tr("Train brake"), lever(1)),
        (tr("Buttons"), [126.0, 35.0, 40.0]),
        (tr("Screen"), [112.6, 69.1, -83.4]),
    ]
    .into_iter()
    .enumerate()
    {
        let Some([x, y]) = cx.desk.project(point) else {
            continue;
        };
        let foot = stage.min + vec2(x * stage.width(), y * stage.height());
        let end = foot + vec2(0.0, if i == 2 { down } else { -up });
        let painter = ui.painter();
        painter.line_segment([foot, end], Stroke::new(1.0, Palette::get().dim));
        let ring = Stroke::new(3.0, Color32::WHITE);
        painter.circle(foot, 6.5, Color32::from_rgb(0x22, 0x3e, 0x66), ring);
        let centre = end + vec2(0.0, if i == 2 { 17.0 } else { -17.0 });
        if tag(ui, centre, name, "") {
            match i {
                0 | 1 => cx.nav.open_lever(levers[i], false),
                2 => cx.nav.go(Page::Buttons),
                _ => cx.nav.go(Page::Screen),
            }
        }
    }
}

/// The views to choose from. The one of the page comes first.
pub fn camera(ui: &mut Ui, cx: &mut Cx<'_>, own: Shot) {
    let name = |shot| match shot {
        Shot::Perspective => tr("Perspective"),
        Shot::Front => tr("Front view"),
        Shot::Overhead => tr("Overhead"),
        Shot::DriveLever => tr("Drive lever"),
        Shot::TrainBrake => tr("Train brake"),
        Shot::Buttons => tr("Buttons"),
        Shot::Screen => "LCD",
    };
    let mut shots = vec![own];
    for shot in [Shot::Perspective, Shot::Front, Shot::Overhead, Shot::Screen] {
        if shot != own {
            shots.push(shot);
        }
    }
    let names: Vec<_> = shots.iter().map(|s| name(*s)).collect();
    let before = shots.iter().position(|s| *s == cx.desk.shot());
    let mut chosen = before.unwrap_or(0);
    let menu = kit::dropdown(ui, "camera", &mut chosen, &names);
    if menu.changed() {
        cx.desk.look(shots[chosen]);
    }
    menu.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr("Camera")));
}

/// The photo of the desk with its parts to click.
pub fn flat(ui: &mut Ui, cx: &mut Cx<'_>) {
    let p = Palette::get();
    let whole = ui.max_rect();
    let [_, r, g, b] = p.floor.to_be_bytes();
    let ground = Color32::from_rgb(r, g, b);
    ui.painter().rect_filled(whole, 0.0, ground);
    let free = whole
        .with_min_y(whole.top() + 100.0)
        .with_max_y(whole.bottom() - 90.0);
    let width = free.width().min(free.height() * 1500.0 / 1050.0);
    let rect = Rect::from_center_size(free.center(), vec2(width, width * 1050.0 / 1500.0));
    let tint = Color32::from_white_alpha(if cx.v.port.is_some() { 255 } else { 150 });
    let photo = egui::Image::new(egui::include_image!("../assets/hero.webp"));
    photo.tint(tint).paint_at(ui, rect);
    fade(ui, rect, ground);

    let axes = cx
        .draft
        .profile(cx.v)
        .map_or(Vec::new(), |p| p.axes.clone());
    let place =
        |x: f32, y: f32| rect.min + vec2(x / 100.0 * rect.width(), y / 100.0 * rect.height());
    let indices = twin::levers(cx.v);
    let levers = axes.iter().filter(|a| a.index != 8);
    for (axis, at) in levers.zip([DRIVE, BRAKE]) {
        let index = usize::from(axis.index);
        let known = indices
            .contains(&Some(index))
            .then(|| twin::position(cx.v, index));
        let value = known
            .flatten()
            .map_or(String::new(), |v| format!("{:.0}%", v * 100.0));
        if tag(ui, place(at.0, at.1), &axis.name, &value) {
            cx.nav.open_lever(index, false);
        }
    }
    if tag(ui, place(SCREEN.0, SCREEN.1), tr("Screen"), "") {
        cx.nav.go(Page::Screen);
    }
    if tag(ui, place(BUTTONS.0, BUTTONS.1), tr("Buttons"), "18") {
        cx.nav.go(Page::Buttons);
    }
}

/// The edges of a photo run into the background.
fn fade(ui: &Ui, rect: Rect, ground: Color32) {
    let mut mesh = egui::Mesh::default();
    let (w, h) = (rect.width() * 0.14, rect.height());
    let mut strip = |from: [egui::Pos2; 2], to: [egui::Pos2; 2]| {
        #[expect(clippy::cast_possible_truncation, reason = "a few corners")]
        let first = mesh.vertices.len() as u32;
        for (at, color) in from
            .map(|p| (p, ground))
            .into_iter()
            .chain(to.map(|p| (p, Color32::TRANSPARENT)))
        {
            mesh.colored_vertex(at, color);
        }
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first + 1, first + 2, first + 3);
    };
    let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    strip([pos2(l, t), pos2(l, b)], [pos2(l + w, t), pos2(l + w, b)]);
    strip([pos2(r, t), pos2(r, b)], [pos2(r - w, t), pos2(r - w, b)]);
    strip(
        [pos2(l, t), pos2(r, t)],
        [pos2(l, t + h * 0.05), pos2(r, t + h * 0.05)],
    );
    strip(
        [pos2(l, b), pos2(r, b)],
        [pos2(l, b - h * 0.16), pos2(r, b - h * 0.16)],
    );
    ui.painter().add(mesh);
}

/// A controller that is not the desk has no picture: its parts in a list.
pub fn list(ui: &mut Ui, cx: &mut Cx<'_>, parts: &[Entry]) {
    let p = Palette::get();
    let whole = ui.max_rect();
    ui.painter().rect_filled(whole, 0.0, p.page);
    let free = whole
        .shrink2(vec2(28.0, 0.0))
        .with_min_y(whole.top() + 110.0)
        .with_max_y(whole.bottom() - 90.0);
    ui.scope_builder(UiBuilder::new().max_rect(free), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("parts")
            .auto_shrink(false)
            .show(ui, |ui| {
                for part in parts {
                    if jump(ui, part.picture, &part.label, None, None).clicked() {
                        go(cx, part);
                    }
                }
            });
    });
}
