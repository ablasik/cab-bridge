//! What the desk keeps of a lever: its range, its zones and whether it has a neutral position.

use crate::number::{byte, narrow};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use cab_bridge::commands::controller::{self as desk, LeverPoint, LeverSettings};
use cab_bridge::error::{BridgeError, Refusal, Result};
use cab_bridge::state::Bridge;
use cab_bridge_ui as kit;
use egui::{Align2, Pos2, Rect, Sense, Ui, pos2, vec2};
use egui_lucide::Lucide;

use crate::controller::{Config, Lever};
use crate::i18n::tr;
use crate::lever;
use crate::page::Cx;
use crate::readout::decimal;
use cab_bridge_ui::Palette;
use cab_bridge_ui::{Setting, setting};
use cab_bridge_ui::{note, paint_icon};

/// The ridge of the desk lever, see docs/4-use.mdx.
const DEFAULT_EMERGENCY: f64 = 14.5;

/// A slider while it moves, and until the desk has stored the value.
#[derive(Default)]
pub struct Slide {
    moved: Option<f64>,
    sent: bool,
}

#[derive(Default)]
pub struct Calibration {
    zone: Slide,
    emergency: Slide,
    /// Changes on their way to the desk.
    pending: Arc<AtomicUsize>,
    /// The desk took a position, and the window has not said so yet.
    stored: Arc<AtomicBool>,
    /// The type that waits for the answer, as the range would be lost: true for two ends.
    asked: Option<bool>,
}

/// A lever of the desk, and where it stands.
pub struct Measured<'a> {
    pub index: usize,
    pub lever: &'a Lever,
    pub raw: Option<i32>,
}

/// The desk takes the whole lever: change the one it has now, and it refuses when that is old again.
fn changed(
    config: &Config,
    index: usize,
    change: impl FnOnce(&mut LeverSettings),
) -> Option<LeverSettings> {
    let lever = config.levers.get(index)?;
    let mut settings = LeverSettings {
        zone: lever.zone,
        emergency: lever.emergency,
        brake: lever.brake,
    };
    change(&mut settings);
    Some(settings)
}

fn set_lever(bridge: &Bridge, index: usize, change: impl FnOnce(&mut LeverSettings)) -> Result {
    let config: Config =
        serde_json::from_value(desk::controller_config(bridge)?).map_err(BridgeError::Answer)?;
    let settings =
        changed(&config, index, change).ok_or(BridgeError::Refused(Refusal::UnknownLever))?;
    desk::set_lever(byte(index), settings, config.revision, bridge)
}

impl Calibration {
    pub fn reset(&mut self) {
        (self.zone, self.emergency, self.asked) = Default::default();
    }

    /// Beside the window: the desk stores it at once and answers when it is done.
    fn set(
        &self,
        cx: &Cx<'_>,
        index: usize,
        change: impl FnOnce(&mut LeverSettings) + Send + 'static,
    ) {
        let pending = Arc::clone(&self.pending);
        pending.fetch_add(1, Ordering::SeqCst);
        cx.link.change_desk(
            move |bridge| set_lever(bridge, index, change),
            move || {
                pending.fetch_sub(1, Ordering::SeqCst);
            },
        );
    }

    /// Range and zones of a lever that the desk has.
    pub fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>, of: &Measured<'_>) {
        let &Measured { index, lever, .. } = of;
        if self.stored.swap(false, Ordering::SeqCst) {
            cx.nav.say(tr("Position stored"));
        }
        ui.add_space(8.0);
        note(ui, tr("The desk stores every change here at once."));
        range(ui, cx, of, &self.stored);
        if lever.brake || lever.cruise_from_stop() {
            return;
        }
        if self.pending.load(Ordering::SeqCst) == 0 {
            for slide in [&mut self.zone, &mut self.emergency] {
                if slide.sent {
                    *slide = Slide::default();
                }
            }
        }
        let hint = tr("As wide as the notch, so that power starts at its edge.");
        let title = tr("Neutral zone");
        if let Some(zone) = percent(
            ui,
            &Percent {
                title,
                hint,
                value: lever.zone,
                range: 0.0..=15.0,
            },
            &mut self.zone,
        ) {
            self.set(cx, index, move |l| l.zone = zone);
        }
        // Only the desk has the emergency brake at the end of a lever.
        if cx.v.config.as_ref().is_none_or(|c| !c.is_desk()) {
            return;
        }
        let title = tr("Emergency brake at the end");
        let on = lever.emergency > 0.0;
        let hint = (!on).then(|| tr("The desk has no other emergency brake button."));
        let mut switched = None;
        setting(
            ui,
            &Setting {
                first: false,
                title,
                hint,
            },
            |ui| {
                let mut now = on;
                if kit::switch(ui, title, &mut now).changed() {
                    switched = Some(now);
                }
            },
            |_, _| {},
        );
        if let Some(now) = switched {
            let emergency = if now { DEFAULT_EMERGENCY } else { 0.0 };
            self.set(cx, index, move |l| l.emergency = emergency);
        }
        if on {
            let title = tr("Travel past full braking");
            let hint = tr("The emergency brake acts in the last 60 % of it.");
            let slide = &mut self.emergency;
            if let Some(zone) = percent(
                ui,
                &Percent {
                    title,
                    hint,
                    value: lever.emergency,
                    range: 3.0..=25.0,
                },
                slide,
            ) {
                self.set(cx, index, move |l| l.emergency = zone);
            }
        }
    }
}

/// What a slider in percent shows.
struct Percent<'a> {
    title: &'a str,
    hint: &'a str,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
}

/// A slider in percent. Returns the value to store, once the slider is let go.
fn percent(ui: &mut Ui, of: &Percent<'_>, slide: &mut Slide) -> Option<f64> {
    let &Percent {
        title,
        hint,
        value,
        ref range,
    } = of;
    let range = range.clone();
    let _p = Palette::get();
    let mut shown = slide.moved.unwrap_or(value);
    let text = format!("{} %", (shown * 10.0).round() / 10.0);
    let text = decimal(text, crate::i18n::language());
    setting(
        ui,
        &Setting {
            first: false,
            title,
            hint: Some(hint),
        },
        |ui| {
            ui.label(kit::strong(text));
        },
        |ui, label| {
            let slider = kit::slider(ui, &mut shown, range, 0.1).labelled_by(label);
            if slider.changed() {
                *slide = Slide {
                    moved: Some(shown),
                    sent: false,
                };
            }
            let held = slider.is_pointer_button_down_on();
            let ready = !held && !slide.sent;
            slide.moved.filter(|_| ready).inspect(|_| slide.sent = true)
        },
    )
}

/// A position to store.
struct Stop {
    point: LeverPoint,
    button: &'static str,
    /// What the end of the bar says.
    end: &'static str,
}

fn stops(lever: &Lever) -> Vec<Stop> {
    let stop = |point, button, end| Stop { point, button, end };
    if lever.brake {
        return vec![
            stop(
                LeverPoint::Low,
                /* tr */ "Brake released",
                "Brake released",
            ),
            stop(
                LeverPoint::High,
                /* tr */ "Emergency brake",
                "Emergency brake",
            ),
        ];
    }
    if lever.cruise_from_stop() {
        return vec![
            stop(LeverPoint::Low, /* tr */ "Off", "Off"),
            stop(LeverPoint::High, /* tr */ "Maximum", "Maximum"),
        ];
    }
    let mut all = vec![
        stop(
            LeverPoint::Low,
            /* tr */ "Store full braking",
            /* tr */ "Emergency brake",
        ),
        stop(
            LeverPoint::Neutral,
            /* tr */ "Store neutral",
            "Neutral",
        ),
        stop(
            LeverPoint::High,
            /* tr */ "Store full throttle",
            /* tr */ "Full throttle",
        ),
    ];
    if lever::centered_drive(lever) {
        all.retain(|s| s.point != LeverPoint::Neutral);
    }
    all
}

/// A live picture of the travel, and a button for each position to store.
fn range(ui: &mut Ui, cx: &Cx<'_>, of: &Measured<'_>, stored: &Arc<AtomicBool>) {
    let &Measured { index, lever, raw } = of;
    let stops = stops(lever);
    let hint = tr(if lever.cruise_from_stop() {
        "Store both end stops. Cruise control is off at the low stop."
    } else if lever::centered_drive(lever) {
        "Store both end stops. The desk calculates neutral from their midpoint."
    } else if lever::manual_drive(lever) {
        "Store both end stops first, then store neutral at the detent."
    } else {
        "Move the lever to a position and click to store it."
    });
    setting(
        ui,
        &Setting {
            first: false,
            title: tr("Range"),
            hint: Some(hint),
        },
        |_| {},
        |ui, _| {
            travel_bar(ui, lever, raw);
            end_names(ui, &stops);
            ui.add_space(8.0);
            if let Some(point) = stop_buttons(ui, lever, &stops) {
                let stored = Arc::clone(stored);
                cx.link.change_desk(
                    move |bridge| {
                        desk::calibrate_lever(byte(index), point, bridge)?;
                        stored.store(true, Ordering::SeqCst);
                        Ok(())
                    },
                    || {},
                );
            }
        },
    );
}

/// Where the lever stands between its ends, with the zones that the desk keeps.
fn travel_bar(ui: &mut Ui, lever: &Lever, raw: Option<i32>) {
    let p = Palette::get();
    let at = raw.and_then(|raw| lever::place(lever, raw));
    let has_neutral =
        !lever.brake && !lever.cruise_from_stop() && lever::has_point(lever, LeverPoint::Neutral);
    let middle = lever::place(lever, lever.neutral).filter(|_| has_neutral);

    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
    let paint = ui.painter().with_clip_rect(bar.intersect(ui.clip_rect()));
    paint.rect_filled(bar, kit::RADIUS, p.track);
    let part = |left: f32, width: f32, color| {
        let from = pos2(bar.left() + left * bar.width(), bar.top());
        let size = vec2(width * bar.width(), bar.height());
        paint.rect_filled(Rect::from_min_size(from, size), 0.0, color);
    };
    if let Some(at) = at {
        let from = middle.unwrap_or(0.0);
        part(from.min(at), (at - from).abs(), p.live);
    }
    if let Some(middle) = middle {
        let zone = narrow(lever.zone) / 100.0;
        part(middle - zone, zone * 2.0, p.line);
        part(0.0, narrow(lever.emergency) / 100.0 * 0.6, p.danger);
    }
    if let Some(at) = at {
        let x = bar.left() + at * bar.width();
        let mark = Rect::from_center_size(Pos2::new(x, bar.center().y), vec2(4.0, 36.0));
        paint.rect_filled(mark, 0.0, p.ink);
    }
}

/// What the ends of the bar are called.
fn end_names(ui: &mut Ui, stops: &[Stop]) {
    let (under, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    let name = |at, anchor, stop: Option<&Stop>| {
        let text = stop.map_or("", |s| tr(s.end));
        let font = egui::FontId::proportional(cab_bridge_ui::size::NOTE);
        ui.painter()
            .text(at, anchor, text, font, Palette::get().dim);
    };
    name(under.left_center(), Align2::LEFT_CENTER, stops.first());
    name(under.right_center(), Align2::RIGHT_CENTER, stops.last());
}

/// A button for each position. Those that are stored have a tick. Returns the position to store.
fn stop_buttons(ui: &mut Ui, lever: &Lever, stops: &[Stop]) -> Option<LeverPoint> {
    let mut chosen = None;
    // The desk takes neutral only between two known ends.
    let ends_first = lever::manual_drive(lever) && !lever::is_calibrated(lever);
    ui.columns(stops.len(), |columns| {
        for (ui, stop) in columns.iter_mut().zip(stops) {
            let enabled = !(ends_first && stop.point == LeverPoint::Neutral);
            let label = tr(stop.button);
            let button = ui
                .add_enabled_ui(enabled, |ui| {
                    // Unlike a wide button this one breaks a long label into two lines.
                    ui.vertical_centered_justified(|ui| {
                        ui.spacing_mut().interact_size.y = 36.0;
                        kit::button(ui, label, kit::Button::Normal)
                    })
                    .inner
                })
                .inner;
            if lever::has_point(lever, stop.point) {
                let at = button.rect.right_top() + vec2(-9.0, 9.0);
                paint_icon(ui, Lucide::Check, at, kit::ICON, Palette::get().success);
                let name = format!("{label}, {}", tr("stored"));
                button
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name));
            }
            if button.clicked() {
                chosen = Some(stop.point);
            }
        }
    });
    chosen
}

/// The type of a lever.
pub struct Kind {
    pub index: usize,
    /// Without a neutral position.
    pub two_ends: bool,
    /// The desk has a range of it.
    pub stored: bool,
}

/// Driving lever or brake. Changing it clears the stored range.
pub fn kind(ui: &mut Ui, cx: &Cx<'_>, calibration: &mut Calibration, of: &Kind) {
    let &Kind {
        index,
        two_ends,
        stored,
    } = of;
    let title = tr("Type");
    let hint = tr(
        "Changing it clears the stored range. A lever with neutral gives no power when its sensor fails, any other stays where it was.",
    );
    let options = [
        tr("Driving, with a neutral position"),
        tr("Train brake or other, two ends"),
    ];
    let mut chosen = usize::from(two_ends);
    setting(
        ui,
        &Setting {
            first: false,
            title,
            hint: Some(hint),
        },
        |_| {},
        |ui, label| {
            ui.spacing_mut().interact_size.x = ui.available_width();
            kit::dropdown(ui, "lever-type", &mut chosen, &options).labelled_by(label);
        },
    );
    let mut other = (chosen != usize::from(two_ends)).then_some(chosen == 1);
    if stored && other.is_some() {
        calibration.asked = other.take();
    }
    if let Some(wanted) = calibration.asked {
        let text = tr("This deletes the stored range of this lever.");
        let answer = kit::ask_danger(ui.ctx(), title, text, tr("Change the type"));
        if answer.is_some() {
            calibration.asked = None;
        }
        other = answer.filter(|yes| *yes).map(|_| wanted);
    }
    if let Some(brake) = other {
        calibration.set(cx, index, move |l| l.brake = brake);
    }
}

/// Shown where the settings would be, without the desk.
pub fn without_desk(ui: &mut Ui) {
    ui.add_space(8.0);
    note(ui, tr("Connect the desk to set its range and zones."));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_keeps_the_rest_of_the_lever() {
        let config: Config = serde_json::from_str(
            r#"{"version":"3.3.0","revision":7,"layout":1,"levers":[
                {"source":6,"low":0,"high":1,"zone":4,"emergency":12,"brake":0}]}"#,
        )
        .unwrap();
        let settings = changed(&config, 0, |l| l.zone = 6.5).unwrap();
        let expected = LeverSettings {
            zone: 6.5,
            emergency: 12.0,
            brake: false,
        };
        assert_eq!(settings, expected);
        assert!(changed(&config, 1, |l| l.zone = 6.5).is_none());
    }
}
