//! The force of a lever with a motor: preset, strength and damping, and the way to its curve.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use cab_bridge::commands::controller as desk;
use cab_bridge_scene::Side;
use cab_bridge_ui as kit;
use egui::{Align2, FontId, Sense, Stroke, Ui, pos2, vec2};

use crate::controller::{Config, Lever, LeverStatus, Live};
use crate::feels::{Feel, NO_FORCE, factory, usual};
use crate::i18n::{Value, format, tr};
use crate::lever::{is_calibrated, needs_manual_neutral};
use crate::page::{CurveStart, Cx, Page};
use cab_bridge_ui::Palette;
use cab_bridge_ui::note;

/// Values that are not on the desk yet.
#[derive(Clone, Copy, PartialEq)]
struct Draft {
    tuning: desk::Tuning,
    /// The settings it was made on.
    revision: Option<u32>,
}

#[derive(Default)]
pub struct Tuning {
    draft: Option<Draft>,
    applying: bool,
    pending: Arc<AtomicUsize>,
    failed: Arc<AtomicBool>,
}

/// The lever to tune.
pub struct Tuned<'a> {
    pub side: Side,
    /// Its number on the controller.
    pub index: usize,
    pub live: Option<&'a Live>,
    /// Where it stands, in degrees.
    pub angle: f32,
}

/// The desk takes a preset: it is quiet, has power and the lever works.
fn ready(config: &Config, live: &Live, index: usize, feel: u8, brake: bool) -> bool {
    let (Some(lever), Some(reading)) = (config.levers.get(index), live.levers.get(index)) else {
        return false;
    };
    let works = || {
        // A preset may be what a lever needs to get its neutral.
        let calibrating = needs_manual_neutral(lever) && is_calibrated(lever);
        let status = reading.status == LeverStatus::Ready
            || reading.status == LeverStatus::NotCalibrated && calibrating;
        status
            && reading.is_driven()
            && live.is_supplied()
            && live.power_board
            && factory().iter().any(|f| f.id == feel && f.brake == brake)
    };
    config.revision.is_some()
        && config.revision == live.revision
        && lever.strength.is_some()
        && live.is_idle()
        && (feel == NO_FORCE || works())
}

/// Why this profile cannot be written now.
fn hindrance(feel: u8) -> &'static str {
    if feel == NO_FORCE || is_known(feel) {
        tr("Preview only. Connect a ready desk with firmware 3.2 or newer and close the game.")
    } else {
        tr(
            "The desk has a force profile that this CabBridge does not know. Get the newer CabBridge, or choose another one.",
        )
    }
}

/// Not for no force, and not for a profile of a newer firmware.
fn is_known(feel: u8) -> bool {
    factory().iter().any(|f| f.id == feel)
}

/// What the desk has. None when it does not say all of it.
fn stored(lever: &Lever) -> Option<desk::Tuning> {
    Some(desk::Tuning {
        feel: lever.feel?,
        strength: lever.strength?,
        damping: lever.damping?,
    })
}

/// The curve that is assigned to the vehicle: assigning alone changes nothing at the lever.
fn linked_curve(ui: &mut Ui, cx: &Cx<'_>, side: Side) {
    let vehicle = cx.v.profile.as_ref().map_or("", |p| p.name.as_str());
    let link = crate::haptics_curve::binding(vehicle, side);
    if let Some(curve) = cx.prefs.values.curve_links.get(&link) {
        let text = format(
            "Curve of this vehicle: {name}. Apply it in the haptics editor.",
            &[Value::new("name", curve)],
        );
        note(ui, text);
    }
}

impl Tuning {
    fn reset(&mut self) {
        self.draft = None;
        self.failed.store(false, Ordering::SeqCst);
    }

    /// The desk answered: a preset that it took is no draft any more.
    fn settle(&mut self) {
        if self.applying && self.pending.load(Ordering::SeqCst) == 0 {
            self.applying = false;
            if !self.failed.load(Ordering::SeqCst) {
                self.draft = None;
            }
        }
    }

    /// True when the calibration is asked for.
    pub fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>, of: &Tuned<'_>) -> bool {
        let p = Palette::get();
        self.settle();
        let busy = self.applying;
        let config = cx.v.config.as_ref();
        let lever = config.and_then(|c| c.levers.get(of.index));
        let revision = config.and_then(|c| c.revision);
        let brake = lever.map_or(of.side == Side::Brake, |l| l.brake);
        let custom = of.live.is_some_and(|l| l.has_custom_curve(of.index));
        let needs_neutral = lever.is_some_and(needs_manual_neutral);
        let shown = self.draft.map_or_else(
            || desk::Tuning {
                feel: lever.and_then(|l| l.feel).unwrap_or_else(|| usual(of.side)),
                strength: lever.and_then(|l| l.strength).unwrap_or(100),
                damping: lever.and_then(|l| l.damping).unwrap_or(0),
            },
            |draft| draft.tuning,
        );

        ui.add_space(8.0);
        if kit::button(ui, tr("Haptics editor"), kit::Button::Normal).clicked() {
            cx.nav
                .open_curve(curve_start(shown, brake, of.side, cx.nav.page));
        }
        linked_curve(ui, cx, of.side);
        if custom {
            let text = tr("Custom curve active. Saving a preset restores factory tuning.");
            ui.colored_label(p.warning, text);
        }
        let angle = of.angle;
        let now = sliders(ui, shown, &Sliders { brake, busy, angle });
        if now != shown {
            let tuning = now;
            let revision = self.draft.map_or(revision, |draft| draft.revision);
            self.draft = Some(Draft { tuning, revision });
        }
        let calibrate = needs_neutral && asks_for_neutral(ui);

        let on_desk = lever.and_then(stored);
        let differs = self.draft.is_some_and(|d| Some(d.tuning) != on_desk);
        let conflict = self.draft.is_some_and(|d| d.revision != revision);
        if conflict && differs {
            ui.add_space(8.0);
            let text = tr("Desk settings changed. Review your draft before applying it.");
            ui.colored_label(p.warning, text);
            if kit::button(ui, tr("Keep my draft"), kit::Button::Normal).clicked() {
                let tuning = now;
                self.draft = Some(Draft { tuning, revision });
            }
        }
        ui.add_space(8.0);
        if self.draft.is_some() {
            let label = tr("Discard changes");
            if kit::action(ui, None, label, kit::Button::Normal, !busy).clicked() {
                self.reset();
            }
        }
        let ready = config
            .zip(of.live)
            .is_some_and(|(config, live)| ready(config, live, of.index, now.feel, brake));
        let enabled = ready && !busy && differs && !conflict;
        let apply = ui.add_enabled_ui(enabled, |ui| {
            kit::wide_button(ui, tr("Apply to desk"), kit::Button::Primary)
        });
        if apply.inner.clicked()
            && let Some(revision) = revision
        {
            self.apply(cx, crate::number::byte(of.index), now, revision);
        }
        if self.failed.load(Ordering::SeqCst) {
            let text = tr("Write rejected. Check the motor and the connection.");
            ui.colored_label(p.danger, text);
        } else if !ready {
            note(ui, hindrance(now.feel));
        } else if !differs && !needs_neutral && !custom {
            note(ui, tr("In sync with desk"));
        }
        calibrate
    }

    fn apply(&mut self, cx: &Cx<'_>, lever: u8, tuning: desk::Tuning, revision: u32) {
        self.applying = true;
        self.failed.store(false, Ordering::SeqCst);
        let (pending, failed) = (Arc::clone(&self.pending), Arc::clone(&self.failed));
        pending.fetch_add(1, Ordering::SeqCst);
        // The refusal is said below the button, not by the window.
        cx.link.change_desk(
            move |bridge| {
                if let Err(e) = desk::set_haptics(lever, tuning, revision, bridge) {
                    tracing::warn!(cause = %e.full(), "The feel of the lever was refused");
                    failed.store(true, Ordering::SeqCst);
                }
                Ok(())
            },
            move || {
                pending.fetch_sub(1, Ordering::SeqCst);
            },
        );
    }
}

/// True when the calibration is asked for.
fn asks_for_neutral(ui: &mut Ui) -> bool {
    ui.add_space(8.0);
    ui.label(tr(
        "Neutral is missing. Calibrate this lever before driving.",
    ));
    kit::button(ui, tr("Calibration"), kit::Button::Normal).clicked()
}

/// The curve editor starts from the preset, or from the usual one of a lever without a known one.
fn curve_start(from: desk::Tuning, brake: bool, side: Side, origin: Page) -> CurveStart {
    let kind = if brake { Side::Brake } else { Side::Drive };
    CurveStart {
        side,
        feel: if is_known(from.feel) {
            from.feel
        } else {
            usual(kind)
        },
        strength: from.strength,
        damping: from.damping,
        origin,
    }
}

/// The lever that the sliders are about.
struct Sliders {
    brake: bool,
    /// A write is on its way.
    busy: bool,
    /// Where the lever stands, in degrees.
    angle: f32,
}

/// The preset with its picture, and what can be changed about it.
fn sliders(ui: &mut Ui, shown: desk::Tuning, of: &Sliders) -> desk::Tuning {
    let &Sliders { brake, busy, angle } = of;
    let mut now = shown;
    ui.add_space(8.0);
    let label = ui.label(tr("Force profile")).id;
    let offered: Vec<&Feel> = factory()
        .iter()
        .filter(|f| f.brake == brake || f.id == shown.feel)
        .collect();
    let mut names = vec![tr("No motor force")];
    names.extend(offered.iter().map(|f| f.name()));
    let place = offered.iter().position(|f| f.id == shown.feel);
    let mut chosen = place.map_or(0, |i| i + 1);
    // Of a newer firmware. Taken for no force, it would be lost with the next change.
    let unknown = place.is_none() && shown.feel != NO_FORCE;
    if unknown {
        chosen = names.len();
        names.push(tr("Unknown force profile"));
    }
    ui.add_enabled_ui(!busy, |ui| {
        ui.spacing_mut().interact_size.x = ui.available_width();
        kit::dropdown(ui, "lever-feel", &mut chosen, &names).labelled_by(label);
    });
    let feel = chosen.checked_sub(1).map(|i| offered.get(i));
    now.feel = feel.map_or(NO_FORCE, |f| f.map_or(shown.feel, |f| f.id));

    ui.add_space(8.0);
    let curve = factory().iter().find(|f| f.id == shown.feel);
    preview(ui, curve, now.strength, angle);
    let movable = is_known(now.feel) && !busy;
    force(ui, tr("Force scale"), &mut now.strength, 25..=100, movable);
    force(ui, tr("Extra damping"), &mut now.damping, 0..=100, movable);
    note(
        ui,
        tr(
            "Damping changes resistance during movement. A new force profile sets its emergency zone and may require neutral calibration.",
        ),
    );
    now
}

/// The name of a slider, with its value at the end of the line.
fn value_line(ui: &mut Ui, title: &str, value: &str) -> egui::Id {
    let mut id = None;
    let name = |ui: &mut Ui| id = Some(ui.label(title).id);
    let value = kit::ends(ui, name, |ui| ui.label(kit::strong(value)).id);
    id.unwrap_or(value)
}

fn force(
    ui: &mut Ui,
    title: &str,
    value: &mut u8,
    range: std::ops::RangeInclusive<u8>,
    enabled: bool,
) {
    ui.add_space(8.0);
    let label = value_line(ui, title, &format!("{value} %"));
    ui.add_enabled_ui(enabled, |ui| {
        kit::slider(ui, value, range, 1.0).labelled_by(label);
    });
}

/// The force over the angle, with a mark where the lever stands.
fn preview(ui: &mut Ui, curve: Option<&Feel>, strength: u8, angle: f32) {
    let p = Palette::get();
    let font = FontId::proportional(cab_bridge_ui::size::SMALL);
    kit::frame(ui, |ui| {
        let line = |ui: &mut Ui, texts: &[&str]| {
            let size = vec2(ui.available_width(), 16.0);
            let (at, _) = ui.allocate_exact_size(size, Sense::hover());
            let places = [
                (at.left_center(), Align2::LEFT_CENTER),
                (at.right_center(), Align2::RIGHT_CENTER),
                (at.center(), Align2::CENTER_CENTER),
            ];
            for (text, (to, anchor)) in texts.iter().zip(places) {
                ui.painter().text(to, anchor, *text, font.clone(), p.dim);
            }
        };
        let force = format!("{} · N", tr("Grip force"));
        let degrees = crate::number::degrees((-angle).into());
        line(ui, &[&force, &degrees]);
        let width = ui.available_width();
        let (at, drawing) =
            ui.allocate_exact_size(vec2(width, width * 128.0 / 300.0), Sense::hover());
        drawing.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Image, true, tr("Force profile"))
        });
        // The same numbers as the old drawing of 300 by 128.
        let scale = width / 300.0;
        let to = |x: f32, y: f32| at.min + vec2(x, y) * scale;
        let axis = Stroke::new(1.0, p.line);
        ui.painter()
            .line_segment([to(0.0, 64.0), to(300.0, 64.0)], axis);
        ui.painter()
            .line_segment([to(150.0, 4.0), to(150.0, 124.0)], axis);
        if let Some(curve) = curve {
            let points = curve
                .points
                .iter()
                .map(|p| {
                    let (degrees, newtons) = (p.angle as f32 / 100.0, p.force as f32 / 100.0);
                    let y = newtons * f32::from(strength) * 0.072;
                    to(150.0 + degrees * 3.35, 64.0 - y)
                })
                .collect();
            ui.painter()
                .add(egui::Shape::line(points, Stroke::new(2.0, p.primary)));
        }
        let x = 150.0 - angle * 3.35;
        let mark = Stroke::new(2.0, Palette::get().live);
        ui.painter()
            .line_segment([pos2(to(x, 0.0).x, at.top()), to(x, 128.0)], mark);
        line(ui, &["−44.3°", "+44.3°", "0°"]);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_needs_a_quiet_desk_and_a_working_lever() {
        let config: Config = serde_json::from_str(
            r#"{"version":"3.3.0","revision":7,"layout":1,"levers":[
                {"source":6,"points":7,"low":0,"high":1,"brake":0,"feel":1,"strength":100}]}"#,
        )
        .unwrap();
        let mut live: Live = serde_json::from_str(
            r#"{"revision":7,"lampSupply":true,"playing":false,
                "levers":[{"raw":1,"status":1,"motor":3}]}"#,
        )
        .unwrap();
        assert!(ready(&config, &live, 0, 1, false));
        assert!(!ready(&config, &live, 0, 10, false), "a brake curve");
        live.playing = Some(true);
        assert!(!ready(&config, &live, 0, 1, false));
        assert!(!ready(&config, &live, 0, 0, false));
    }
}
