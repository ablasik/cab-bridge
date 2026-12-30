//! What lies over the picture of the desk: the names of its parts and the choice of the camera.

use cab_bridge_scene::{Pose, Shot, Side};
use egui::{Color32, Rect, Stroke, Ui, UiBuilder, vec2};

use crate::desk_page::{Entry, go, lever_number};
use crate::i18n::tr;
use crate::page::{Cx, Page};
use cab_bridge_brand::DARK;
use cab_bridge_ui::jump;
use cab_bridge_ui::{self as kit, Palette, rgb};

/// Radius of a lever, from its axle to the grip, in millimetres.
const GRIP: f32 = 114.0;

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
        if kit::tag(ui, end + vec2(0.0, name), target.name(), "") {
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
