//! What lies over the picture of the desk: the names of its parts and the choice of the camera. And the flat picture
//! that can take its place.

use dragon_bridge::models::KNOB_AXIS;
use dragon_bridge_scene::{Pose, Shot, Side};
use egui::{Color32, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};

use crate::desk_page::{Entry, go, lever_number};
use crate::i18n::tr;
use crate::page::{Cx, Page};
use crate::twin;
use crate::widgets::{heading, jump};
use dragon_bridge_brand::DARK;
use dragon_bridge_ui::{self as kit, Palette, rgb};

/// Radius of a lever, from its axle to the grip, in millimetres.
const GRIP: f32 = 114.0;

/// Places on the photo, in percent.
const DRIVE: Vec2 = vec2(20.0, 18.5);
const BRAKE: Vec2 = vec2(68.0, 7.5);
const SCREEN: Vec2 = vec2(42.0, 9.0);
const BUTTONS: Vec2 = vec2(49.5, 57.0);
/// The size of the photo.
const PHOTO: Vec2 = vec2(1500.0, 1050.0);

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

/// The part of the desk behind a name.
#[derive(Clone, Copy, PartialEq)]
enum Target {
    Lever(Side),
    Buttons,
    Screen,
}

impl Target {
    const ALL: [Self; 4] = [
        Self::Lever(Side::Drive),
        Self::Lever(Side::Brake),
        Self::Buttons,
        Self::Screen,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Lever(Side::Drive) => tr("Drive lever"),
            Self::Lever(Side::Brake) => tr("Train brake"),
            Self::Buttons => tr("Buttons"),
            Self::Screen => tr("Screen"),
        }
    }

    /// Where it is in the scene.
    fn point(self, pose: &Pose) -> [f32; 3] {
        match self {
            Self::Lever(side) => {
                let (sin, cos) = side.of(pose.levers).to_radians().sin_cos();
                let x = match side {
                    Side::Drive => 0.0,
                    Side::Brake => 251.0,
                };
                [x, GRIP * cos, 16.0 + GRIP * sin]
            }
            Self::Buttons => [126.0, 35.0, 40.0],
            Self::Screen => [112.6, 69.1, -83.4],
        }
    }
}

/// The names of the parts on the whole desk, each on a stem that ends at its part.
pub fn labels(ui: &Ui, cx: &mut Cx<'_>, stage: Rect, pose: &Pose) {
    let small = stage.height() < 560.0;
    let (up, down) = if small { (24.0, 55.0) } else { (48.0, 90.0) };
    for target in Target::ALL {
        let Some([x, y]) = cx.desk.project(target.point(pose)) else {
            continue;
        };
        // The buttons lie in front: their name hangs below them.
        let (stem, name) = if target == Target::Buttons {
            (down, 17.0)
        } else {
            (-up, -17.0)
        };
        let foot = stage.min + vec2(x, y) * stage.size();
        let end = foot + vec2(0.0, stem);
        let painter = ui.painter();
        painter.line_segment([foot, end], Stroke::new(1.0, Palette::get().dim));
        let ring = Stroke::new(3.0, Color32::WHITE);
        painter.circle(foot, 6.5, rgb(DARK.page), ring);
        if tag(ui, end + vec2(0.0, name), target.name(), "") {
            match target {
                Target::Lever(side) => cx.nav.open_lever(lever_number(cx, side)),
                Target::Buttons => cx.nav.go(Page::Buttons),
                Target::Screen => cx.nav.go(Page::Screen),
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
    if menu.changed()
        && let Some(&shot) = shots.get(chosen)
    {
        cx.desk.look(shot);
    }
    menu.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr("Camera")));
}

/// The photo of the desk with its parts to click.
pub fn flat(ui: &Ui, cx: &mut Cx<'_>) {
    let whole = ui.max_rect();
    let ground = Palette::get().floor;
    ui.painter().rect_filled(whole, 0.0, ground);
    let free = whole
        .with_min_y(whole.top() + 100.0)
        .with_max_y(whole.bottom() - 90.0);
    let width = free.width().min(free.height() * PHOTO.x / PHOTO.y);
    let rect = Rect::from_center_size(free.center(), vec2(width, width * PHOTO.y / PHOTO.x));
    let tint = Color32::from_white_alpha(if cx.v.port.is_some() { 255 } else { 150 });
    let photo = egui::Image::new(egui::include_image!("../assets/hero.webp"));
    photo.tint(tint).paint_at(ui, rect);
    fade(ui, rect, ground);

    let axes = cx
        .draft
        .profile(cx.v)
        .map_or(Vec::new(), |p| p.axes.clone());
    let place = |percent: Vec2| rect.min + percent / 100.0 * rect.size();
    let indices = twin::levers(cx.v);
    let levers = axes.iter().filter(|a| a.index != KNOB_AXIS);
    for (axis, at) in levers.zip([DRIVE, BRAKE]) {
        let index = usize::from(axis.index);
        let known = indices
            .contains(&Some(index))
            .then(|| twin::position(cx.v, index));
        let value = known
            .flatten()
            .map_or(String::new(), |v| format!("{:.0}%", v * 100.0));
        if tag(ui, place(at), &axis.name, &value) {
            cx.nav.open_lever(index);
        }
    }
    if tag(ui, place(SCREEN), tr("Screen"), "") {
        cx.nav.go(Page::Screen);
    }
    if tag(ui, place(BUTTONS), tr("Buttons"), "18") {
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
