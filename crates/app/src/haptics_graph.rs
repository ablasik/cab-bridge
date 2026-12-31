//! The chart of the grip force, with points that can be dragged.

use egui::{
    Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    vec2,
};

use crate::haptics_curve::{END, Guard, Knot, Profile, Spot, Way, Ways, force_at, move_point};
use crate::i18n::tr;
use crate::number::{narrow, whole};
use cab_bridge_ui::Palette;

/// The chart is drawn in a picture of this size and scaled into the window.
const SIZE: egui::Vec2 = vec2(760.0, 326.0);

#[derive(Clone, Copy)]
struct Scale {
    at: Pos2,
    zoom: f32,
}

impl Scale {
    fn point(self, x: f32, y: f32) -> Pos2 {
        self.at + vec2(x, y) * self.zoom
    }

    fn rect(self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.point(x, y), vec2(w, h) * self.zoom)
    }

    /// Angle in 0.01 degrees and force in 0.01 N.
    fn knot(self, x: f64, force: f64) -> Pos2 {
        self.point(across(x), 154.0 - narrow(force) * 0.22)
    }

    fn spot(self, pos: Pos2) -> Spot {
        let p = (pos - self.at) / self.zoom;
        let x = whole(((p.x - 390.0) / 344.0 * END as f32).into());
        Spot {
            x: x.clamp(-END, END),
            force: whole(((154.0 - p.y) / 0.22).into()),
        }
    }

    /// A line through the points, with their force times `gain`.
    fn line(self, knots: &[Knot], way: Way, gain: f64) -> Vec<Pos2> {
        let at = |k: &Knot| self.knot(f64::from(k.x), f64::from(k.force(way)) * gain);
        knots.iter().map(at).collect()
    }
}

fn across(x: f64) -> f32 {
    390.0 + narrow(x) / END as f32 * 344.0
}

/// A curve laid beside the edited one.
pub struct Overlay {
    pub points: Vec<Knot>,
    /// Its force scale, 1 for the whole force.
    pub gain: f64,
}

/// What the pointer holds since it was pressed.
#[derive(Clone, Copy)]
enum Held {
    Point(Grabbed),
    Cursor,
}

/// A point under the pointer. A click alone does not move it.
#[derive(Clone, Copy)]
struct Grabbed {
    point: usize,
    /// From the pointer to the middle of the point, so that it does not jump there.
    offset: egui::Vec2,
    /// Where the pointer was pressed. None once it went far enough to drag.
    from: Option<Pos2>,
}

impl Grabbed {
    /// Where the point goes with the pointer at `pos`. None until it is a drag.
    fn drag(&mut self, pos: Pos2) -> Option<Pos2> {
        self.from = self.from.filter(|from| from.distance(pos) < SLACK);
        self.from.is_none().then(|| pos + self.offset)
    }
}

/// How near the pointer has to be to a point, in points of the screen: a target of 24, as WCAG 2.2 asks for.
const REACH: f32 = 12.0;
/// How far a pressed point has to go before it moves.
const SLACK: f32 = 3.0;

pub struct Graph<'a> {
    pub profile: &'a Profile,
    pub points: &'a [Knot],
    pub guard: &'a Guard,
    pub compare: Option<Overlay>,
    /// The direction that is shown, and those that an edit changes.
    pub way: Way,
    pub ways: Ways,
    pub selected: usize,
    /// In degrees.
    pub cursor: f64,
}

#[derive(Default)]
pub struct Touched {
    pub select: Option<usize>,
    /// An angle in degrees.
    pub seek: Option<f64>,
    pub change: Option<Profile>,
}

impl Graph<'_> {
    pub fn show(&self, ui: &mut Ui) -> Touched {
        let width = ui.available_width();
        let height = (width * SIZE.y / SIZE.x).min(ui.ctx().content_rect().height() * 0.36);
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Canvas, true, tr("Force profile"))
        });
        let zoom = (width / SIZE.x).min(height / SIZE.y);
        let scale = Scale {
            at: rect.center() - SIZE * zoom / 2.0,
            zoom,
        };
        self.paint(ui, scale);
        let near = |pos: Pos2| {
            let distance = |k: &Knot| {
                scale
                    .knot(f64::from(k.x), f64::from(k.force(self.way)))
                    .distance(pos)
            };
            let points = self.profile.points.iter().enumerate();
            points
                .map(|(i, k)| (i, distance(k)))
                .filter(|(_, d)| *d <= REACH)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        };
        self.describe(ui, scale);
        if let Some(pos) = response.hover_pos() {
            ui.ctx().set_cursor_icon(match near(pos) {
                Some(i) if (self.profile.points.get(i)).is_some_and(|k| self.guard.locked(k.x)) => {
                    CursorIcon::NotAllowed
                }
                Some(_) => CursorIcon::Grab,
                None => CursorIcon::Crosshair,
            });
        }

        let mut touched = Touched::default();
        let id = response.id.with("held");
        let (pressed, down, pos, moved) = ui.input(|i| {
            let p = &i.pointer;
            (
                p.primary_pressed(),
                p.primary_down(),
                p.interact_pos(),
                p.delta() != egui::Vec2::ZERO,
            )
        });
        let mut held: Option<Held> = ui.data(|d| d.get_temp(id));
        if let Some(pos) = pos {
            if pressed && response.contains_pointer() {
                held = Some(if let Some(i) = near(pos) {
                    touched.select = Some(i);
                    Held::Point(self.grab(scale, i, pos))
                } else {
                    touched.seek = Some(f64::from(scale.spot(pos).x) / 100.0);
                    Held::Cursor
                });
            } else if let Some(held) = held.as_mut().filter(|_| moved) {
                match held {
                    Held::Point(grabbed) => {
                        if let Some(at) = grabbed.drag(pos) {
                            let (i, to) = (grabbed.point, scale.spot(at));
                            touched.change = move_point(self.profile, i, self.ways, self.guard, to);
                        }
                    }
                    Held::Cursor => {
                        touched.seek = Some(f64::from(scale.spot(pos).x) / 100.0);
                    }
                }
            }
        }
        ui.data_mut(|d| match held.filter(|_| down) {
            Some(held) => {
                d.insert_temp(id, held);
            }
            None => d.remove::<Held>(id),
        });
        touched
    }

    fn grab(&self, scale: Scale, point: usize, pos: Pos2) -> Grabbed {
        let middle = |k: &Knot| scale.knot(f64::from(k.x), f64::from(k.force(self.way)));
        let offset = self.profile.points.get(point).map(|k| middle(k) - pos);
        Grabbed {
            point,
            offset: offset.unwrap_or_default(),
            from: Some(pos),
        }
    }

    /// Names every point for a screen reader and shows its values under the pointer.
    fn describe(&self, ui: &Ui, scale: Scale) {
        for (i, k) in self.profile.points.iter().enumerate() {
            let centre = scale.knot(f64::from(k.x), f64::from(k.force(self.way)));
            let at = Rect::from_center_size(centre, vec2(14.0, 14.0) * scale.zoom);
            let name = format!(
                "{:.2}° · {:.2} N",
                f64::from(k.x) / 100.0,
                f64::from(k.force(self.way)) / 100.0
            );
            let point = ui.interact(at, ui.scope_id().with(("point", i)), Sense::hover());
            point.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &name));
            point.on_hover_text(name);
        }
    }

    fn paint(&self, ui: &Ui, s: Scale) {
        let p = Palette::get();
        let plot = s.rect(46.0, 22.0, 688.0, 264.0);
        self.paint_ground(ui, s, plot);
        paint_grid(ui, s);
        self.paint_curves(ui, s);
        self.paint_points(ui, s);
        let edge = Stroke::new(1.0, p.line);
        ui.painter()
            .rect_stroke(plot, 6.0 * s.zoom, edge, StrokeKind::Inside);
    }

    /// The plot with the bands that no curve may change or leave.
    fn paint_ground(&self, ui: &Ui, s: Scale, plot: Rect) {
        let p = Palette::get();
        let painter = ui.painter();
        let fill = |rect: Rect, color: Color32, opacity: f32| {
            painter.rect_filled(rect, 0.0, color.gamma_multiply(opacity));
        };
        fill(s.rect(46.0, 6.0, 688.0, 16.0), p.danger, 0.09);
        fill(s.rect(46.0, 286.0, 688.0, 9.0), p.danger, 0.09);
        painter.rect_filled(plot, 6.0 * s.zoom, p.hover.gamma_multiply(0.35));
        if let Some(last) = self.guard.brake.last() {
            let width = across(f64::from(last.x)) - 46.0;
            fill(s.rect(46.0, 22.0, width, 264.0), p.danger, 0.14);
        }
        let lo = across(f64::from(self.guard.lo.x));
        let width = across(f64::from(self.guard.hi.x)) - lo;
        fill(s.rect(lo, 22.0, width, 264.0), p.live, 0.23);
    }

    fn paint_curves(&self, ui: &Ui, s: Scale) {
        let p = Palette::get();
        let painter = ui.painter();
        if let Some(overlay) = &self.compare {
            painter.extend(Shape::dashed_line(
                &s.line(&overlay.points, self.way, overlay.gain),
                Stroke::new(2.0 * s.zoom, p.dim),
                6.0 * s.zoom,
                4.0 * s.zoom,
            ));
        }
        let gain = f64::from(self.profile.strength) / 100.0;
        for way in [Way::Away, Way::Back] {
            let (opacity, width) = if way == self.way {
                (1.0, 2.8)
            } else {
                (0.55, 1.9)
            };
            let stroke = Stroke::new(width * s.zoom, way_color(way).gamma_multiply(opacity));
            painter.add(Shape::line(s.line(self.points, way, gain), stroke));
        }
        painter.extend(Shape::dashed_line(
            &s.line(&self.profile.points, self.way, 1.0),
            Stroke::new(1.0, way_color(self.way).gamma_multiply(0.55)),
            3.0 * s.zoom,
            4.0 * s.zoom,
        ));
        let at = self.cursor * 100.0;
        let x = across(at);
        painter.line_segment(
            [s.point(x, 18.0), s.point(x, 290.0)],
            Stroke::new(2.5 * s.zoom, p.live),
        );
        let force = force_at(self.points, at, self.way) * gain;
        painter.circle_filled(s.knot(at, force), 5.0 * s.zoom, p.live);
    }

    fn paint_points(&self, ui: &Ui, s: Scale) {
        let p = Palette::get();
        let ink = way_color(self.way);
        for (i, k) in self.profile.points.iter().enumerate() {
            let centre = s.knot(f64::from(k.x), f64::from(k.force(self.way)));
            let edge = if self.guard.locked(k.x) {
                p.warning
            } else {
                ink
            };
            let (radius, fill) = if i == self.selected {
                (7.0, ink)
            } else {
                (4.7, p.card)
            };
            let edge = Stroke::new(2.0 * s.zoom, edge);
            if self.guard.locked(k.x) {
                // A square, not only another colour: it cannot be moved.
                let place = Rect::from_center_size(centre, Vec2::splat(2.0 * radius * s.zoom));
                ui.painter()
                    .rect(place, 0.0, fill, edge, StrokeKind::Middle);
            } else {
                ui.painter().circle(centre, radius * s.zoom, fill, edge);
            }
        }
    }
}

fn way_color(way: Way) -> Color32 {
    let p = Palette::get();
    match way {
        Way::Away => p.primary,
        Way::Back => p.success,
    }
}

/// The lines of the force and the angle with their numbers.
fn paint_grid(ui: &Ui, s: Scale) {
    let p = Palette::get();
    let painter = ui.painter();
    let text = |x, y, align, label: String| {
        let font = FontId::proportional((14.0 * s.zoom).max(cab_bridge_ui::size::SMALL));
        painter.text(s.point(x, y), align, label, font, p.dim);
    };
    for n in (-600..=600).step_by(200) {
        let y = 154.0 - n as f32 * 0.22;
        let ink = if n == 0 { p.dim } else { p.line };
        painter.line_segment([s.point(46.0, y), s.point(734.0, y)], Stroke::new(1.0, ink));
        text(34.0, y, Align2::RIGHT_CENTER, (n / 100).to_string());
    }
    for n in (-4000..=4000).step_by(1000) {
        let x = across(f64::from(n));
        let line = [s.point(x, 22.0), s.point(x, 286.0)];
        painter.line_segment(line, Stroke::new(1.0, p.line));
        text(x, 307.0, Align2::CENTER_CENTER, format!("{}°", n / 100));
    }
    text(20.0, 10.0, Align2::LEFT_CENTER, "N".into());
    let limit = format!("{} ±6 N", tr("Editor limit"));
    text(54.0, 14.0, Align2::LEFT_CENTER, limit);
}
