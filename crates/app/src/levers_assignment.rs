//! The function of a lever in the game, and the stored positions of a lever that stops at each.

use crate::i18n::Value;
use cab_bridge::commands::serial::{has_calibration, save_calibration};
use cab_bridge::models::{AxisCalibration, AxisMapping};
use cab_bridge_ui as kit;
use egui::{Align2, Sense, Ui, vec2};

use crate::i18n::{self, tr};
use crate::lever::step_hysteresis;
use crate::page::Cx;
use crate::readout::assign_lever;
use cab_bridge_ui::Palette;
use cab_bridge_ui::heading;
use cab_bridge_ui::{Setting, setting};

/// A lever that stops at each of its positions.
pub struct Stepped<'a> {
    pub axis: &'a AxisMapping,
    /// The position it stands at.
    pub step: Option<usize>,
    /// Its setting is the first one of the panel.
    pub first: bool,
}

/// What the driver has begun with the stored positions.
#[derive(Default)]
pub struct Input {
    /// The positions taken so far.
    captured: Option<Vec<i32>>,
    /// The question before the stored ones are deleted is open.
    forget: bool,
}

/// Stops that are not evenly spaced can be stored.
pub fn steps(ui: &mut Ui, cx: &mut Cx<'_>, of: &Stepped<'_>, input: &mut Input) {
    let Input { captured, forget } = input;
    let &Stepped { axis, step, first } = of;
    let labels = &axis.step_labels;
    let raw = cx.v.raw_axes.get(usize::from(axis.index));
    let raw = raw.filter(|_| cx.v.receiving());
    let raw = raw.copied().unwrap_or(-1);
    let lit = captured.as_ref().map(Vec::len).or(step);
    let hint = captured
        .is_none()
        .then(|| tr("Store them only when the lever and the game disagree."));
    let mut save = None;
    setting(
        ui,
        &Setting {
            first,
            title: tr("Positions"),
            hint,
        },
        |_| {},
        |ui, _| {
            positions(ui, labels, lit);
            ui.add_space(12.0);
            match captured {
                Some(taken) => match capture(ui, cx, &Capture { labels, raw }, taken) {
                    Captured::Waiting => {}
                    Captured::Cancelled => *captured = None,
                    Captured::Stops(stops) => save = Some(stops),
                },
                None => {
                    ui.horizontal_wrapped(|ui| {
                        let store = ui.add_enabled_ui(cx.v.port.is_some(), |ui| {
                            kit::button(ui, tr("Store the positions"), kit::Button::Normal)
                        });
                        let store = store
                            .inner
                            .on_disabled_hover_text(tr("Connect the desk first."));
                        if store.clicked() {
                            *captured = Some(Vec::new());
                        }
                        let stored = has_calibration(axis.index, cx.link.bridge());
                        let even = ui.add_enabled_ui(stored, |ui| {
                            kit::button(ui, tr("Even spacing"), kit::Button::Ghost)
                        });
                        if even.inner.clicked() {
                            *forget = true;
                        }
                    });
                }
            }
        },
    );
    let mut said = tr("Positions stored");
    if *forget {
        let text = tr("This deletes the stored positions of this lever.");
        let answer = kit::ask_danger(ui.ctx(), tr("Even spacing"), text, tr("Delete"));
        *forget = answer.is_none();
        if answer == Some(true) {
            save = Some(AxisCalibration::default());
            said = tr("Stored positions deleted");
        }
    }
    if let Some(stops) = save {
        match save_calibration(axis.index, stops, cx.link.bridge()) {
            Ok(()) => cx.nav.say(said),
            Err(e) => cx.nav.fail(&e),
        }
        *captured = None;
    }
}

/// The positions of the lever, the one it stands at lit.
fn positions(ui: &mut Ui, labels: &[String], lit: Option<usize>) {
    let p = Palette::get();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        let room = ui.available_width() + 4.0;
        let width = (room / labels.len() as f32 - 4.5).max(28.0);
        for (i, label) in labels.iter().enumerate() {
            let (rect, place) = ui.allocate_exact_size(vec2(width, 36.0), Sense::hover());
            let on = lit == Some(i);
            let (fill, ink) = if on {
                (p.live, p.on_live)
            } else {
                (p.track, p.ink)
            };
            ui.painter().rect_filled(rect, kit::RADIUS, fill);
            let number = (i + 1).to_string();
            let font = heading(cab_bridge_ui::size::BODY);
            ui.painter()
                .text(rect.center(), Align2::CENTER_CENTER, number, font, ink);
            place.on_hover_text(label);
        }
    });
}

/// What the capture of the positions waits for.
struct Capture<'a> {
    labels: &'a [String],
    /// Where the lever stands now, -1 while unknown.
    raw: i32,
}

enum Captured {
    Waiting,
    Cancelled,
    Stops(AxisCalibration),
}

/// One position after the other, until all of them are taken.
fn capture(ui: &mut Ui, cx: &mut Cx<'_>, of: &Capture<'_>, taken: &mut Vec<i32>) -> Captured {
    let &Capture { labels, raw } = of;

    let name = labels.get(taken.len()).map_or("", String::as_str);
    ui.label(i18n::format(
        "Move the lever to: {name}",
        &[Value::new("name", name)],
    ));
    let mut cancel = false;
    let mut stored = Captured::Waiting;
    ui.horizontal_wrapped(|ui| {
        let store = ui.add_enabled_ui(raw >= 0, |ui| {
            kit::button(ui, tr("Store"), kit::Button::Primary)
        });
        if store.inner.clicked() {
            taken.push(raw);
            if taken.len() >= labels.len() {
                if let Some(hysteresis) = step_hysteresis(taken) {
                    stored = Captured::Stops(AxisCalibration {
                        step_thresholds: std::mem::take(taken),
                        hysteresis,
                    });
                } else {
                    cx.nav
                        .complain(tr("The positions did not follow each other. Start again."));
                    taken.clear();
                }
            }
        }
        cancel = kit::button(ui, tr("Cancel"), kit::Button::Normal).clicked();
    });
    if cancel {
        stored = Captured::Cancelled;
    }
    stored
}

/// The lever whose function in the game is chosen.
pub struct Assigned<'a> {
    pub index: u8,
    pub axis: Option<&'a AxisMapping>,
    /// The functions to choose from.
    pub axes: &'a [AxisMapping],
    pub first: bool,
}

pub fn function(ui: &mut Ui, cx: &mut Cx<'_>, of: &Assigned<'_>) {
    let &Assigned {
        index,
        axis,
        axes,
        first,
    } = of;
    let title = tr("Function in the game");
    let mut from = None;
    setting(
        ui,
        &Setting {
            first,
            title,
            hint: None,
        },
        |_| {},
        |ui, label| {
            ui.spacing_mut().interact_size.x = ui.available_width();
            let current = axis.map_or_else(|| tr("Not used"), |a| &a.name);
            kit::dropdown_menu(ui, "lever-function", current, |ui| {
                for a in axes {
                    if ui.selectable_label(a.index == index, &a.name).clicked() {
                        from = Some(a.index);
                    }
                }
            })
            .labelled_by(label);
        },
    );
    if let Some(from) = from {
        cx.draft.change(cx.v, |p| assign_lever(p, index, from));
    }
}
