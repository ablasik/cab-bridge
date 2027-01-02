//! A round knob that is turned and pressed like a real one.

use egui::{Key, Modifiers, Response, Sense, Stroke, Ui, Vec2, vec2};

use crate::theme::Palette;

/// The clicks of one turn.
const CLICKS: f32 = 24.0;
/// How long the hand rests on the knob before it counts as held, in seconds.
const REST: f64 = 0.3;
/// How far the hand may slip and still press, in points.
const SLIP: f32 = 6.0;
/// The way of the wheel for one click, in points.
const NOTCH: f32 = 36.0;

/// What a hand did to the knob in this frame.
pub struct Touched {
    /// To the right above 0.
    pub clicks: i32,
    pub pressed: bool,
    /// Held down at this moment.
    pub held: bool,
}

#[derive(Clone, Copy, Default)]
struct Grip {
    /// Where the hand was, as an angle from the centre.
    angle: Option<f32>,
    /// The part of a click that is not reached yet.
    rest: f32,
    held: bool,
}

/// `color` is that of its cap. `turned` is where it stands, in clicks. With `keys` the arrows and Enter work it while nothing else has the focus.
pub fn knob(ui: &mut Ui, name: &str, color: egui::Color32, turned: i32, keys: bool) -> Touched {
    let (rect, response) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let id = response.id;
    let mut grip: Grip = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let was_held = grip.held;
    let centre = rect.center();

    let down = response.is_pointer_button_down_on();
    let place = response.interact_pointer_pos().filter(|_| down);
    if let Some(place) = place {
        let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(place);
        let slipped = from.distance(place) > SLIP;
        let since = ui.input(|i| {
            i.pointer
                .press_start_time()
                .map_or(0.0, |start| i.time - start)
        });
        grip.held |= !slipped && grip.angle.is_none() && since > REST;
        let arm = place - centre;
        if slipped && arm.length() > SLIP {
            let angle = arm.angle();
            let before = grip.angle.unwrap_or_else(|| (from - centre).angle());
            grip.rest += (Vec2::angled(angle - before)).angle() / std::f32::consts::TAU * CLICKS;
            grip.angle = Some(angle);
        }
        ui.ctx().request_repaint();
    } else {
        grip.angle = None;
        grip.held = false;
    }
    if response.hovered() {
        grip.rest -= ui.input(|i| i.smooth_scroll_delta().y) / NOTCH;
        ui.ctx().set_cursor_icon(if down {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::Grab
        });
    }
    let whole = grip.rest.trunc();
    grip.rest -= whole;
    #[expect(clippy::cast_possible_truncation, reason = "a few clicks")]
    let mut clicks = whole as i32;

    if response.has_focus() {
        let filter = egui::EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
    }
    let free = keys && ui.memory(|m| m.focused().is_none());
    if response.has_focus() || free {
        for (key, way) in [
            (Key::ArrowLeft, -1),
            (Key::ArrowUp, -1),
            (Key::ArrowRight, 1),
            (Key::ArrowDown, 1),
        ] {
            let times = ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, key));
            clicks += way * i32::try_from(times).unwrap_or(0);
        }
    }
    // With the focus Enter is a click already.
    let enter = free && ui.input(|i| i.key_down(Key::Enter));
    let held = grip.held || enter;
    ui.data_mut(|d| d.insert_temp(id, grip));

    paint(ui, &response, color, turned + clicks, down || enter);
    super::controls::focus_ring(ui, &response);
    Touched {
        clicks,
        pressed: response.clicked() && !was_held,
        held,
    }
}

fn paint(ui: &Ui, response: &Response, color: egui::Color32, turned: i32, down: bool) {
    let p = Palette::get();
    let centre = response.rect.center();
    let radius = response.rect.width() / 2.0;
    let painter = ui.painter();
    let step = std::f32::consts::TAU / CLICKS;
    for tick in 0..24_u8 {
        let way = Vec2::angled(f32::from(tick) * step);
        let ends = [centre + way * (radius - 4.0), centre + way * (radius - 1.0)];
        painter.line_segment(ends, Stroke::new(1.0, p.edge));
    }
    let cap = radius - if down { 9.0 } else { 7.0 };
    let fill = if down || response.hovered() {
        color.gamma_multiply(0.85)
    } else {
        color
    };
    painter.circle(centre, cap, fill, Stroke::new(1.0, p.edge));
    let turned = i16::try_from(turned.rem_euclid(24)).unwrap_or(0);
    let way = Vec2::angled(f32::from(turned) * step - std::f32::consts::FRAC_PI_2);
    let pointer = [centre + way * (cap - 14.0), centre + way * (cap - 4.0)];
    painter.line_segment(pointer, Stroke::new(3.0, p.on_live));
}
