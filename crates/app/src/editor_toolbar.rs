//! The bar over the form: what can be done with the profile, and what is wrong with it.

use crate::i18n::Value;
use cab_bridge::error::{Fault, Item};
use cab_bridge::profile::ValidationResult;
use cab_bridge_ui as kit;
use egui::{RichText, Ui};
use egui_lucide::Lucide;

use super::{Editor, Name, Tab, Then};
use crate::errors;
use crate::i18n::{self, tr};
use crate::page::Cx;
use crate::widgets::Step;
use cab_bridge_ui::Palette;

/// True when the driver goes back to the vehicles.
pub fn show(ui: &mut Ui, editor: &mut Editor, cx: &mut Cx<'_>) -> bool {
    let name = editor.draft.as_ref().map(|d| d.name.clone());
    let vehicle = editor.draft.as_ref().map(|d| d.title().to_owned());
    let title = match &name {
        None => tr("Vehicle editor"),
        Some(name) if name.is_empty() => tr("New vehicle"),
        Some(name) => vehicle.as_ref().unwrap_or(name),
    };
    let (saved, dirty) = (editor.selected.is_some(), editor.dirty);
    // Without a profile that is the title already.
    let mut note = match &name {
        None => String::new(),
        Some(name) if name.is_empty() => tr("Vehicle editor").to_owned(),
        Some(name) => format!("{} · {name}", tr("Vehicle editor")),
    };
    if dirty {
        note = format!("{note} · {}", tr("Unsaved changes"));
    }
    let head = kit::EditorHead { title, note: &note };
    kit::editor_head(ui, &head, |ui| {
        if name.is_none() {
            return;
        }
        let normal = kit::Button::Normal;
        // From the right, the most important one first. Some take the saved file.
        let save = Some(Lucide::Save);
        if kit::action(ui, save, tr("Save"), kit::Button::Primary, dirty).clicked() {
            editor.request(cx, Then::Save);
        }
        let copy = Some(Lucide::CopyPlus);
        if kit::action(ui, copy, tr("Save As"), normal, true).clicked() {
            editor.name_dialog(Name::SaveAs, cx);
        }
        let export = Some(Lucide::Download);
        let first = tr("Save the vehicle first.");
        let export = kit::action(ui, export, tr("Export"), normal, saved && !dirty);
        if export.on_disabled_hover_text(first).clicked() {
            editor.export(cx);
        }
        let undo = Some(Lucide::Undo2);
        let any = !editor.steps.undo.is_empty();
        if kit::action(ui, undo, tr("Undo"), normal, any).clicked() {
            editor.step(Step::Undo);
        }
        let play = Some(Lucide::Play);
        let play = kit::action(ui, play, tr("Use"), normal, saved && !dirty);
        if play.on_disabled_hover_text(first).clicked() {
            editor.request(cx, Then::Activate);
        }
    })
}

/// The tab with the field that a fault is about.
fn tab_of(fault: &Fault) -> Option<Tab> {
    Some(match fault {
        Fault::NoName | Fault::NoLocomotive | Fault::Empty => Tab::General,
        Fault::TooMany { item, .. }
        | Fault::Unnamed { item, .. }
        | Fault::SameIndex { item, .. }
        | Fault::HighIndex { item, .. } => match item {
            Item::Axis => Tab::Axes,
            Item::Button => Tab::Buttons,
            Item::Led => Tab::Leds,
            Item::Gauge => Tab::Gauges,
            Item::ScreenControl => Tab::Screen,
        },
        Fault::SameTopic(_)
        | Fault::NoZero(_)
        | Fault::NeutralOutside(_)
        | Fault::NeverZero(_)
        | Fault::StepValues(_) => Tab::Axes,
        Fault::Thresholds(_) | Fault::Threshold(_) | Fault::NoSuchButton(_) => Tab::Leds,
        Fault::Decimals(_) => Tab::Gauges,
        Fault::Options { .. } | Fault::Unordered(_) => Tab::Screen,
        Fault::NoSpan(_) | Fault::Wildcard(_) | Fault::LongName { .. } => return None,
    })
}

/// The faults and warnings, folded to their counts. Returns the tab of a fault that was clicked.
pub fn validation(ui: &mut Ui, expanded: &mut bool, result: &ValidationResult) -> Option<Tab> {
    let p = Palette::get();
    let (errors, warnings) = (result.errors.len(), result.warnings.len());
    if errors + warnings == 0 {
        return None;
    }
    let what = if errors > 0 {
        tr("The vehicle has faults")
    } else {
        tr("Warnings")
    };
    let fold = if *expanded {
        Lucide::ChevronUp
    } else {
        Lucide::ChevronDown
    };
    kit::controls(ui, |ui| {
        for (count, color) in [(errors, p.danger), (warnings, p.warning)] {
            if count > 0 {
                ui.add(kit::icon(Lucide::CircleAlert, kit::ICON, color));
                ui.label(
                    RichText::new(count.to_string())
                        .size(cab_bridge_ui::size::SMALL)
                        .color(color),
                );
            }
        }
        let text = RichText::new(what)
            .size(cab_bridge_ui::size::SMALL)
            .color(p.dim);
        let label = (text, kit::icon(fold, kit::ICON, p.dim));
        if kit::button(ui, label, kit::Button::Ghost).clicked() {
            *expanded = !*expanded;
        }
    });
    if *expanded { lines(ui, result) } else { None }
}

/// Every fault and warning in words. Returns the tab of a fault that was clicked.
fn lines(ui: &mut Ui, result: &ValidationResult) -> Option<Tab> {
    let p = Palette::get();
    let mut chosen = None;
    let tabs = result.errors.iter().map(tab_of);
    let tabs = tabs.chain(result.warnings.iter().map(|_| None));
    let lines = || {
        let errors = result.errors.iter().map(|e| (true, errors::fault(e)));
        errors.chain(result.warnings.iter().map(|w| (false, errors::doubt(w))))
    };
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if kit::button(ui, tr("Copy all"), kit::Button::Ghost).clicked() {
                let all: Vec<String> = lines()
                    .map(|(bad, text)| {
                        let pattern = if bad {
                            /* tr */
                            "ERROR: {text}"
                        } else {
                            /* tr */
                            "WARN: {text}"
                        };
                        i18n::format(pattern, &[Value::new("text", &text)])
                    })
                    .collect();
                ui.ctx().copy_text(all.join("\n"));
            }
        });
    });
    let area = egui::ScrollArea::vertical()
        .id_salt("faults")
        .auto_shrink([false, true])
        .max_height(112.0);
    kit::scroll_in(ui, area, |ui| {
        for ((bad, text), tab) in lines().zip(tabs) {
            let color = if bad { p.danger } else { p.warning };
            ui.horizontal(|ui| {
                ui.add(kit::icon(Lucide::CircleAlert, kit::ICON, color));
                let text = RichText::new(text)
                    .size(cab_bridge_ui::size::SMALL)
                    .color(p.ink);
                if let Some(tab) = tab {
                    if ui.link(text).clicked() {
                        chosen = Some(tab);
                    }
                } else {
                    ui.add(egui::Label::new(text).wrap());
                }
            });
        }
    });
    chosen
}
