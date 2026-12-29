//! The function of a lever in the game, and the stored positions of a lever that stops at each.

use dragon_bridge::commands::serial::save_calibration;
use dragon_bridge::models::{AxisCalibration, AxisMapping};
use dragon_bridge_ui as kit;
use egui::{Align2, Sense, Ui, vec2};

use crate::i18n::{self, tr};
use crate::lever::step_hysteresis;
use crate::levers_widgets::setting;
use crate::page::Cx;
use crate::readout::assign_lever;
use crate::widgets::heading;
use dragon_bridge_ui::Palette;

/// Stops that are not evenly spaced can be stored. `captured` is what was stored so far.
pub fn steps(
    ui: &mut Ui,
    cx: &mut Cx<'_>,
    axis: &AxisMapping,
    step: Option<usize>,
    captured: &mut Option<Vec<i32>>,
    first: bool,
) {
    let p = Palette::get();
    let labels = &axis.step_labels;
    let raw = cx.v.raw_axes.get(usize::from(axis.index));
    let raw = raw.copied().unwrap_or(-1);
    let lit = captured.as_ref().map(Vec::len).or(step);
    let hint = captured
        .is_none()
        .then(|| tr("Store them only when the lever and the game disagree."));
    let mut save = None;
    setting(
        ui,
        first,
        tr("Positions"),
        hint,
        |_| {},
        |ui, _| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                let room = ui.available_width() + 4.0;
                let width = (room / labels.len() as f32 - 4.5).max(28.0);
                for (i, label) in labels.iter().enumerate() {
                    let (rect, place) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
                    let on = lit == Some(i);
                    let (fill, ink) = if on {
                        (p.live, egui::Color32::from_rgb(0x1d, 0x16, 0x05))
                    } else {
                        (p.track, p.ink)
                    };
                    ui.painter().rect_filled(rect, 4.0, fill);
                    let number = (i + 1).to_string();
                    let font = heading(14.0);
                    ui.painter()
                        .text(rect.center(), Align2::CENTER_CENTER, number, font, ink);
                    place.on_hover_text(label);
                }
            });
            ui.add_space(10.0);
            match captured {
                Some(taken) => {
                    let name = labels.get(taken.len()).map_or("", String::as_str);
                    ui.label(i18n::format("Move the lever to: {name}", &[("name", name)]));
                    let mut cancel = false;
                    ui.horizontal_wrapped(|ui| {
                        let store = ui.add_enabled_ui(raw >= 0, |ui| {
                            kit::button(ui, tr("Store"), kit::Button::Primary)
                        });
                        if store.inner.clicked() {
                            taken.push(raw);
                            if taken.len() >= labels.len() {
                                match step_hysteresis(taken) {
                                    Some(hysteresis) => {
                                        save = Some(AxisCalibration {
                                            step_thresholds: std::mem::take(taken),
                                            hysteresis,
                                        });
                                    }
                                    None => {
                                        cx.nav.complain(tr(
                                            "The positions did not follow each other. Start again.",
                                        ));
                                        taken.clear();
                                    }
                                }
                            }
                        }
                        cancel = kit::button(ui, tr("Cancel"), kit::Button::Normal).clicked();
                    });
                    if cancel {
                        *captured = None;
                    }
                }
                None => {
                    ui.horizontal_wrapped(|ui| {
                        let store = ui.add_enabled_ui(cx.v.port.is_some(), |ui| {
                            kit::button(ui, tr("Store the positions"), kit::Button::Normal)
                        });
                        if store.inner.clicked() {
                            *captured = Some(Vec::new());
                        }
                        if kit::button(ui, tr("Even spacing"), kit::Button::Ghost).clicked() {
                            save = Some(AxisCalibration::default());
                        }
                    });
                }
            }
        },
    );
    if let Some(stops) = save {
        match save_calibration(axis.index, stops, &cx.link.bridge) {
            Ok(()) => cx.nav.say(tr("Positions stored")),
            Err(e) => cx.nav.complain(i18n::error(&e)),
        }
        *captured = None;
    }
}

pub fn function(
    ui: &mut Ui,
    cx: &mut Cx<'_>,
    index: u8,
    axis: Option<&AxisMapping>,
    axes: &[AxisMapping],
    first: bool,
) {
    let title = tr("Function in the game");
    let mut from = None;
    setting(
        ui,
        first,
        title,
        None,
        |_| {},
        |ui, label| {
            ui.spacing_mut().interact_size.x = ui.available_width();
            let current = axis.map_or(tr("Not used"), |a| &a.name);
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
