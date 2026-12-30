//! The bar over the form: what can be done with the profile, and what is wrong with it.

use crate::i18n::Value;
use cab_bridge::profile::ValidationResult;
use cab_bridge_ui as kit;
use egui::{RichText, Ui};
use egui_lucide::Lucide;

use super::{Editor, Name, Then};
use crate::errors;
use crate::i18n::{self, tr};
use crate::page::Cx;
use cab_bridge_ui::Palette;

/// True when the driver goes back to the vehicles.
pub fn show(ui: &mut Ui, editor: &mut Editor, cx: &mut Cx<'_>) -> bool {
    let name = editor.draft.as_ref().map(|d| d.name.clone());
    let vehicle = editor.draft.as_ref().map(|d| d.title().to_owned());
    let title = match &name {
        None => tr("Profile editor"),
        Some(name) if name.is_empty() => tr("New profile"),
        Some(name) => vehicle.as_ref().unwrap_or(name),
    };
    let (saved, dirty) = (editor.selected.is_some(), editor.dirty);
    // Without a profile that is the title already.
    let mut note = match &name {
        None => String::new(),
        Some(name) if name.is_empty() => tr("Profile editor").to_owned(),
        Some(name) => format!("{} · {name}", tr("Profile editor")),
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
            editor.name_dialog(Name::SaveAs);
        }
        let export = Some(Lucide::Download);
        if kit::action(ui, export, tr("Export"), normal, saved && !dirty).clicked() {
            editor.export(cx);
        }
        let undo = Some(Lucide::Undo2);
        if kit::action(ui, undo, tr("Revert"), normal, dirty && saved).clicked() {
            editor.revert(cx);
        }
        let play = Some(Lucide::Play);
        if kit::action(ui, play, tr("Activate"), normal, saved && !dirty).clicked() {
            editor.request(cx, Then::Activate);
        }
    })
}

/// The faults and warnings, folded to their counts.
pub fn validation(ui: &mut Ui, expanded: &mut bool, result: &ValidationResult) {
    let p = Palette::get();
    let (errors, warnings) = (result.errors.len(), result.warnings.len());
    if errors + warnings == 0 {
        return;
    }
    let what = if errors > 0 {
        tr("Profile has issues")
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
    if !*expanded {
        return;
    }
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
    egui::ScrollArea::vertical()
        .id_salt("faults")
        .max_height(112.0)
        .show(ui, |ui| {
            for (bad, text) in lines() {
                let color = if bad { p.danger } else { p.warning };
                ui.horizontal(|ui| {
                    ui.add(kit::icon(Lucide::CircleAlert, kit::ICON, color));
                    ui.add(
                        egui::Label::new(
                            RichText::new(text)
                                .size(cab_bridge_ui::size::SMALL)
                                .color(p.ink),
                        )
                        .wrap(),
                    );
                });
            }
        });
}
