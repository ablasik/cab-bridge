//! The bar over the form: what can be done with the profile, and what is wrong with it.

use crate::i18n::Value;
use dragon_bridge::profile::ValidationResult;
use dragon_bridge_ui as kit;
use egui::{RichText, Ui};
use egui_lucide::Lucide;

use super::{Editor, Name, Then};
use crate::errors;
use crate::i18n::{self, tr};
use crate::page::Cx;
use crate::widgets::heading;
use dragon_bridge_ui::Palette;

fn button(ui: &mut Ui, picture: Lucide, label: &str, kind: kit::Button, enabled: bool) -> bool {
    let label = (kit::icon(picture, 15.0, kind.ink()), label);
    ui.add_enabled_ui(enabled, |ui| kit::button(ui, label, kind))
        .inner
        .clicked()
}

pub fn show(ui: &mut Ui, editor: &mut Editor, cx: &mut Cx<'_>) {
    let p = Palette::get();
    let Some(draft) = &editor.draft else { return };
    let title = if draft.name.is_empty() {
        tr("New profile").to_owned()
    } else {
        draft.name.clone()
    };
    let saved = editor.selected.is_some();
    let dirty = editor.dirty;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(title).font(heading(15.0)).color(p.ink));
        if dirty {
            ui.label(
                RichText::new(tr("Unsaved changes"))
                    .size(12.0)
                    .color(p.primary),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // From the right: Activate, Revert, Export, Save As, Save. The first and the third take the saved file.
            if button(
                ui,
                Lucide::Play,
                tr("Activate"),
                kit::Button::Normal,
                saved && !dirty,
            ) {
                editor.request(cx, Then::Activate);
            }
            if button(
                ui,
                Lucide::Undo2,
                tr("Revert"),
                kit::Button::Normal,
                dirty && saved,
            ) {
                editor.revert(cx);
            }
            if button(
                ui,
                Lucide::Download,
                tr("Export"),
                kit::Button::Normal,
                saved && !dirty,
            ) {
                editor.export(cx);
            }
            if button(
                ui,
                Lucide::CopyPlus,
                tr("Save As"),
                kit::Button::Normal,
                true,
            ) {
                editor.name_dialog(Name::SaveAs);
            }
            if button(ui, Lucide::Save, tr("Save"), kit::Button::Primary, dirty) {
                editor.request(cx, Then::Save);
            }
        });
    });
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
    ui.horizontal(|ui| {
        for (count, color) in [(errors, p.danger), (warnings, p.warning)] {
            if count > 0 {
                ui.add(kit::icon(Lucide::CircleAlert, 14.0, color));
                ui.label(RichText::new(count.to_string()).size(12.0).color(color));
            }
        }
        let text = RichText::new(what).size(12.0).color(p.dim);
        let label = (text, kit::icon(fold, 13.0, p.dim));
        if kit::button(ui, label, kit::Button::Small).clicked() {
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
            if kit::button(ui, tr("Copy all"), kit::Button::Small).clicked() {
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
                    ui.add(kit::icon(Lucide::CircleAlert, 13.0, color));
                    ui.add(egui::Label::new(RichText::new(text).size(12.0).color(p.ink)).wrap());
                });
            }
        });
}
