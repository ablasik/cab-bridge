//! What the desk keeps of a lever: its range, its zones and whether it has a neutral position.

use crate::number::{byte, narrow};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use dragon_bridge::commands::controller as desk;
use dragon_bridge::state::Bridge;
use dragon_bridge_ui as kit;
use egui::{Align2, Pos2, Rect, Sense, Ui, pos2, vec2};
use egui_lucide::Lucide;

use crate::controller::{Config, Lever};
use crate::i18n::tr;
use crate::lever::{self, HIGH, LOW, NEUTRAL};
use crate::levers_widgets::setting;
use crate::page::Cx;
use crate::readout::decimal;
use crate::widgets::{heading, icon, note};
use dragon_bridge_ui::Palette;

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
}

type Change = fn(&mut Lever, f64);

/// The desk takes the whole lever: change the one it has now, and it refuses when that is old again.
fn changed(config: &Config, index: usize, value: f64, change: Change) -> Option<Lever> {
    let mut lever = config.levers.get(index)?.clone();
    change(&mut lever, value);
    Some(lever)
}

fn set_lever(bridge: &Bridge, index: usize, value: f64, change: Change) -> Result<(), String> {
    let config: Config =
        serde_json::from_value(desk::controller_config(bridge)?).map_err(|e| e.to_string())?;
    let l = changed(&config, index, value, change).ok_or("Unknown lever")?;
    desk::set_lever(
        byte(index),
        l.zone,
        l.emergency,
        l.brake,
        config.revision,
        bridge,
    )
}

impl Calibration {
    pub fn reset(&mut self) {
        (self.zone, self.emergency) = Default::default();
    }

    /// Beside the window: the desk stores it at once and answers when it is done.
    fn set(&self, cx: &Cx<'_>, index: usize, value: f64, change: Change) {
        let pending = self.pending.clone();
        pending.fetch_add(1, Ordering::SeqCst);
        cx.link.change_desk(
            move |bridge| set_lever(bridge, index, value, change),
            move || {
                pending.fetch_sub(1, Ordering::SeqCst);
            },
        );
    }

    /// Range and zones of a lever that the desk has.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx<'_>,
        index: usize,
        lever: &Lever,
        raw: Option<i32>,
    ) {
        range(ui, cx, index, lever, raw);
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
        if let Some(zone) = percent(ui, title, hint, lever.zone, 0.0..=15.0, &mut self.zone) {
            self.set(cx, index, zone, |l, v| l.zone = v);
        }
        // Only the desk has the emergency brake at the end of a lever.
        if cx.v.config.as_ref().is_none_or(|c| c.layout != 1) {
            return;
        }
        let title = tr("Emergency brake at the end");
        let on = lever.emergency > 0.0;
        let hint = (!on).then(|| tr("The desk has no other emergency brake button."));
        let mut switched = None;
        setting(
            ui,
            false,
            title,
            hint,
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
            self.set(cx, index, emergency, |l, v| l.emergency = v);
        }
        if on {
            let title = tr("Travel past full braking");
            let hint = tr("The emergency brake acts in the last 60 % of it.");
            let slide = &mut self.emergency;
            if let Some(e) = percent(ui, title, hint, lever.emergency, 3.0..=25.0, slide) {
                self.set(cx, index, e, |l, v| l.emergency = v);
            }
        }
    }
}

/// A slider in percent. The value to store, once it is let go.
fn percent(
    ui: &mut Ui,
    title: &str,
    hint: &str,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
    slide: &mut Slide,
) -> Option<f64> {
    let p = Palette::get();
    let mut shown = slide.moved.unwrap_or(value);
    let text = format!("{} %", (shown * 10.0).round() / 10.0);
    let text = decimal(text, dragon_bridge_ui::text::language());
    setting(
        ui,
        false,
        title,
        Some(hint),
        |ui| {
            ui.label(egui::RichText::new(text).font(heading(14.0)).color(p.ink));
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

/// The positions to store, by their bit, with the name of the button and of the end of the bar.
fn points(lever: &Lever) -> Vec<(u8, &'static str, &'static str)> {
    if lever.brake {
        return vec![
            (LOW, /* tr */ "Brake released", "Brake released"),
            (HIGH, /* tr */ "Emergency brake", "Emergency brake"),
        ];
    }
    if lever.cruise_from_stop() {
        return vec![
            (LOW, /* tr */ "Off", "Off"),
            (HIGH, /* tr */ "Maximum", "Maximum"),
        ];
    }
    let mut all = vec![
        (
            LOW,
            /* tr */ "Brake, to the stop",
            /* tr */ "Emergency brake",
        ),
        (NEUTRAL, /* tr */ "Neutral", "Neutral"),
        (
            HIGH,
            /* tr */ "Throttle, to the stop",
            /* tr */ "Full throttle",
        ),
    ];
    if lever::centered_drive(lever) {
        all.retain(|p| p.0 != NEUTRAL);
    }
    all
}

/// A live picture of the travel, and a button for each position to store.
fn range(ui: &mut Ui, cx: &mut Cx<'_>, index: usize, lever: &Lever, raw: Option<i32>) {
    let p = Palette::get();
    let manual = lever::manual_drive(lever);
    let points = points(lever);
    let hint = tr(if lever.cruise_from_stop() {
        "Store both end stops. Cruise control is off at the low stop."
    } else if lever::centered_drive(lever) {
        "Store both end stops. The desk calculates neutral from their midpoint."
    } else if manual {
        "Store both end stops first, then store neutral at the detent."
    } else {
        "Move the lever to a position and click to store it."
    });
    let at = raw.and_then(|raw| lever::place(lever, raw));
    let ends = !lever.brake && !lever.cruise_from_stop();
    let middle = (ends && lever::has_point(lever, NEUTRAL))
        .then(|| lever::place(lever, lever.neutral))
        .flatten();
    setting(
        ui,
        false,
        tr("Range"),
        Some(hint),
        |_| {},
        |ui, _| {
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            let paint = ui.painter().with_clip_rect(bar.intersect(ui.clip_rect()));
            paint.rect_filled(bar, 6.0, p.track);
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
                let mark = Rect::from_center_size(Pos2::new(x, bar.center().y), vec2(4.0, 34.0));
                paint.rect_filled(mark, 0.0, p.ink);
            }
            let (under, _) = ui.allocate_exact_size(vec2(bar.width(), 18.0), Sense::hover());
            let font = egui::FontId::proportional(13.0);
            let (first, last) = (points[0].2, points[points.len() - 1].2);
            let paint = ui.painter();
            paint.text(
                under.left_center(),
                Align2::LEFT_CENTER,
                tr(first),
                font.clone(),
                p.dim,
            );
            paint.text(
                under.right_center(),
                Align2::RIGHT_CENTER,
                tr(last),
                font,
                p.dim,
            );
            ui.add_space(8.0);
            ui.columns(points.len(), |columns| {
                for (ui, (bit, label, _)) in columns.iter_mut().zip(&points) {
                    let stored = lever::has_point(lever, *bit);
                    let enabled = !(manual && *bit == NEUTRAL && !lever::is_calibrated(lever));
                    let label = tr(label);
                    let button = ui.add_enabled_ui(enabled, |ui| {
                        ui.vertical_centered_justified(|ui| {
                            ui.spacing_mut().interact_size.y = 36.0;
                            kit::button(ui, label, kit::Button::Normal)
                        })
                        .inner
                    });
                    let button = button.inner;
                    if stored {
                        let at = button.rect.right_top() + vec2(-9.0, 9.0);
                        icon(ui, Lucide::Check, at, 14.0, p.success);
                        let name = format!("{label}, {}", tr("stored"));
                        button.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name)
                        });
                    }
                    if button.clicked() {
                        let point = match *bit {
                            LOW => "low",
                            NEUTRAL => "neutral",
                            _ => "high",
                        };
                        cx.link.change_desk(
                            move |bridge| desk::calibrate_lever(byte(index), point.into(), bridge),
                            || {},
                        );
                    }
                }
            });
        },
    );
}

/// Driving lever or brake. Changing it clears the stored range.
pub fn kind(
    ui: &mut Ui,
    cx: &mut Cx<'_>,
    calibration: &Calibration,
    index: usize,
    two_ends: bool,
    first: bool,
) {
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
        first,
        title,
        Some(hint),
        |_| {},
        |ui, label| {
            ui.spacing_mut().interact_size.x = ui.available_width();
            kit::dropdown(ui, "lever-type", &mut chosen, &options).labelled_by(label);
        },
    );
    if chosen != usize::from(two_ends) {
        calibration.set(cx, index, chosen as f64, |l, v| l.brake = v != 0.0);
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
        let l = changed(&config, 0, 6.5, |l, v| l.zone = v).unwrap();
        assert_eq!((l.zone, l.emergency, l.brake), (6.5, 12.0, false));
        assert!(changed(&config, 1, 6.5, |l, v| l.zone = v).is_none());
    }
}
