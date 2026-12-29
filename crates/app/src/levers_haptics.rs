//! The force of a lever with a motor: preset, strength and damping, and the way to its curve.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use dragon_bridge::commands::controller as desk;
use dragon_bridge_ui as kit;
use egui::{Align2, FontId, Sense, Stroke, Ui, pos2, vec2};

use crate::controller::{Config, Live, NOT_CALIBRATED, OK};
use crate::feels::{Feel, factory};
use crate::i18n::tr;
use crate::lever::{is_calibrated, needs_manual_neutral};
use crate::page::{CurveStart, Cx};
use crate::widgets::note;
use dragon_bridge_ui::Palette;

#[derive(Clone, Copy, PartialEq)]
struct Tune {
    feel: u8,
    strength: u8,
    damping: u8,
    /// The settings it was made on.
    revision: Option<u32>,
}

#[derive(Default)]
pub struct Tuning {
    draft: Option<Tune>,
    applying: bool,
    pending: Arc<AtomicUsize>,
    failed: Arc<AtomicBool>,
}

/// The desk takes a preset: it is quiet, has power and the lever works.
fn ready(config: &Config, live: &Live, index: usize, feel: u8, brake: bool) -> bool {
    let Some(lever) = config.levers.get(index) else {
        return false;
    };
    let works = || {
        let calibrating = needs_manual_neutral(lever) && is_calibrated(lever);
        live.levers.get(index).is_some_and(|s| {
            (s.status == OK || s.status == NOT_CALIBRATED && calibrating)
                && s.motor == Some(3)
                && s.fault == 0
        }) && live.lamp_supply
            && live.power_board
            && !live.lamp_short
            && !live.weak_five
            && factory().iter().any(|f| f.id == feel && f.brake == brake)
    };
    config.revision.is_some()
        && config.revision == live.revision
        && lever.strength.is_some()
        && live.playing == Some(false)
        && live.sweeping != Some(true)
        && (feel == 0 || works())
}

impl Tuning {
    pub fn reset(&mut self) {
        self.draft = None;
        self.failed.store(false, Ordering::SeqCst);
    }

    /// `side` is 0 for the drive lever. `angle` is where the lever stands, in degrees. True asks
    /// for the calibration.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx<'_>,
        side: usize,
        index: usize,
        live: Option<&Live>,
        angle: f32,
    ) -> bool {
        let p = Palette::get();
        if self.applying && self.pending.load(Ordering::SeqCst) == 0 {
            self.applying = false;
            if !self.failed.load(Ordering::SeqCst) {
                self.draft = None;
            }
        }
        let busy = self.applying;
        let config = cx.v.config.as_ref();
        let lever = config.and_then(|c| c.levers.get(index));
        let revision = config.and_then(|c| c.revision);
        let stored = Tune {
            feel: lever.and_then(|l| l.feel).unwrap_or([1, 10][side]),
            strength: lever.and_then(|l| l.strength).unwrap_or(100),
            damping: lever.and_then(|l| l.damping).unwrap_or(0),
            revision,
        };
        let mut now = self.draft.unwrap_or(stored);
        let shown = now;
        let brake = lever.map_or(side == 1, |l| l.brake);
        let curve = factory().iter().find(|f| f.id == now.feel);
        let custom = live.is_some_and(|l| l.custom_mask & (1 << index) != 0);
        let needs_neutral = lever.is_some_and(needs_manual_neutral);
        let mut calibrate = false;

        ui.add_space(6.0);
        if kit::button(ui, tr("Edit force curve"), kit::Button::Normal).clicked() {
            cx.nav.open_curve(CurveStart {
                side,
                feel: match now.feel {
                    0 => [1, 10][usize::from(brake)],
                    feel => feel,
                },
                strength: now.strength,
                damping: now.damping,
                origin: cx.nav.page,
            });
        }
        if custom {
            let text = tr("Custom curve active. Saving a preset restores factory tuning.");
            ui.colored_label(p.warning, text);
        }
        ui.add_space(6.0);
        let label = ui.label(tr("Force profile")).id;
        let offered: Vec<&Feel> = factory()
            .iter()
            .filter(|f| f.brake == brake || f.id == now.feel)
            .collect();
        let mut names = vec![tr("No motor force")];
        names.extend(offered.iter().map(|f| f.name()));
        let mut chosen = offered
            .iter()
            .position(|f| f.id == now.feel)
            .map_or(0, |i| i + 1);
        ui.add_enabled_ui(!busy, |ui| {
            ui.spacing_mut().interact_size.x = ui.available_width();
            kit::dropdown(ui, "lever-feel", &mut chosen, &names).labelled_by(label);
        });
        now.feel = chosen.checked_sub(1).map_or(0, |i| offered[i].id);

        ui.add_space(6.0);
        preview(ui, curve, now.strength, angle);
        let movable = now.feel != 0 && !busy;
        force(ui, tr("Force scale"), &mut now.strength, 25..=100, movable);
        force(ui, tr("Extra damping"), &mut now.damping, 0..=100, movable);
        note(
            ui,
            tr(
                "Damping changes resistance during movement. A new force profile sets its emergency zone and may require neutral calibration.",
            ),
        );
        if needs_neutral {
            ui.add_space(6.0);
            ui.label(tr(
                "Neutral is missing. Calibrate this lever before driving.",
            ));
            calibrate = kit::button(ui, tr("Calibration"), kit::Button::Normal).clicked();
        }
        if now != shown {
            self.draft = Some(now);
        }

        let differs = self.draft.is_some_and(|d| {
            let l = |v: Option<u8>| v;
            Some(d.feel) != l(lever.and_then(|l| l.feel))
                || Some(d.strength) != l(lever.and_then(|l| l.strength))
                || Some(d.damping) != l(lever.and_then(|l| l.damping))
        });
        let conflict = self.draft.is_some_and(|d| d.revision != revision);
        if conflict && differs {
            ui.add_space(6.0);
            let text = tr("Desk settings changed. Review your draft before applying it.");
            ui.colored_label(p.warning, text);
            if kit::button(ui, tr("Keep my draft"), kit::Button::Normal).clicked() {
                self.draft = Some(Tune { revision, ..now });
            }
        }
        ui.add_space(6.0);
        if self.draft.is_some() {
            let undo =
                ui.add_enabled_ui(!busy, |ui| kit::button(ui, tr("Undo"), kit::Button::Normal));
            if undo.inner.clicked() {
                self.reset();
            }
        }
        let ready = match (config, live) {
            (Some(c), Some(l)) => ready(c, l, index, now.feel, brake),
            _ => false,
        };
        let enabled = ready && !busy && differs && !conflict;
        let apply = ui.add_enabled_ui(enabled, |ui| {
            ui.vertical_centered_justified(|ui| {
                kit::button(ui, tr("Apply to desk"), kit::Button::Primary)
            })
            .inner
        });
        if apply.inner.clicked()
            && let Some(revision) = revision
        {
            self.apply(cx, crate::number::byte(index), now, revision);
        }
        if self.failed.load(Ordering::SeqCst) {
            let text = tr("Write rejected. Check drive and connection.");
            ui.colored_label(p.danger, text);
        } else if !ready {
            note(
                ui,
                tr(
                    "Preview only. Connect a ready desk with firmware 3.2 or newer and close the game.",
                ),
            );
        } else if !differs && !needs_neutral && !custom {
            note(ui, tr("In sync with desk"));
        }
        calibrate
    }

    fn apply(&mut self, cx: &Cx<'_>, lever: u8, t: Tune, revision: u32) {
        self.applying = true;
        self.failed.store(false, Ordering::SeqCst);
        let (pending, failed) = (self.pending.clone(), self.failed.clone());
        pending.fetch_add(1, Ordering::SeqCst);
        // The refusal is said below the button, not by the window.
        cx.link.change_desk(
            move |bridge| {
                let sent =
                    desk::set_haptics(lever, t.feel, t.strength, t.damping, revision, bridge);
                if let Err(e) = sent {
                    log::warn!("Force preset: {e}");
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

fn force(
    ui: &mut Ui,
    title: &str,
    value: &mut u8,
    range: std::ops::RangeInclusive<u8>,
    enabled: bool,
) {
    ui.add_space(6.0);
    let label = ui.label(format!("{title} · {value}%")).id;
    ui.add_enabled_ui(enabled, |ui| {
        kit::slider(ui, value, range, 1.0).labelled_by(label);
    });
}

/// The force over the angle, with a mark where the lever stands.
fn preview(ui: &mut Ui, curve: Option<&Feel>, strength: u8, angle: f32) {
    let p = Palette::get();
    let font = FontId::proportional(12.0);
    egui::Frame::new()
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(8.0)
        .inner_margin(8.0)
        .show(ui, |ui| {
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
            let degrees = format!("{:.1}°", -angle);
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
                    .map(|&(x, y)| {
                        let (x, y) = (x as f32 / 100.0, y as f32 / 100.0);
                        to(150.0 + x * 3.35, 64.0 - y * f32::from(strength) * 0.072)
                    })
                    .collect();
                ui.painter()
                    .add(egui::Shape::line(points, Stroke::new(2.0, p.primary)));
            }
            let x = 150.0 - angle * 3.35;
            let mark = Stroke::new(2.0, egui::Color32::from_rgb(0xe6, 0x92, 0x36));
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
