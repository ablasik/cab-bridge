//! The profiles beside the form, and what can be done with one.

use cab_bridge::models::ProfileSummary;
use cab_bridge_ui::{self as kit, Palette, Row};
use egui::{Response, Ui};
use egui_lucide::Lucide;

use super::{Editor, Name, Then};
use crate::i18n::tr;
use crate::page::Cx;
use crate::widgets::Marks;

pub fn show(ui: &mut Ui, editor: &mut Editor, cx: &mut Cx<'_>) {
    let ink = Palette::get().ink;
    kit::controls(ui, |ui| {
        kit::ends(
            ui,
            |ui| kit::subtitle(ui, tr("Vehicles")),
            |ui| {
                let import = tr("Import a vehicle");
                if kit::icon_button(ui, Lucide::FolderInput, import, ink).clicked() {
                    editor.import(cx);
                }
                let keys = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::N);
                if kit::icon_button_with_keys(ui, Lucide::Plus, tr("New vehicle"), keys).clicked() {
                    editor.request(cx, Then::New);
                }
            },
        );
    });
    ui.add_space(4.0);
    kit::list_line(ui);
    let changed = editor.is_changed(cx);
    let actions = match editor.selected {
        // One below the other: the text is too long for half of the width.
        Some(_) if changed => 92.0,
        Some(_) => 48.0,
        None => 0.0,
    };
    let mut list = ui.available_rect_before_wrap();
    list.max.y -= actions;
    ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
        kit::scroll(ui, "profiles", |ui| {
            let active = cx.v.profile.as_ref().map(|a| a.name.as_str());
            for s in &cx.v.profiles {
                let marks = Marks {
                    chosen: editor.selected.as_ref() == Some(&s.name),
                    active: active == Some(&s.name),
                };
                if profile_row(ui, s, marks).clicked() {
                    editor.request(cx, Then::Select(s.name.clone()));
                }
            }
        });
    });
    if editor.selected.is_some() {
        let own = |s: &ProfileSummary| s.own && Some(&s.name) == editor.selected.as_ref();
        let deletable = cx.v.profiles.iter().any(own);
        ui.add_space(8.0);
        if changed {
            changed_actions(ui, editor, cx);
        } else {
            selected_actions(ui, editor, cx, deletable);
        }
    }
}

/// What can be done with the selected profile. One that comes with the app cannot be deleted.
fn selected_actions(ui: &mut Ui, editor: &mut Editor, cx: &Cx<'_>, deletable: bool) {
    ui.columns_const(|[left, right]| {
        if kit::wide_button(left, tr("Duplicate"), kit::Button::Normal).clicked() {
            editor.name_dialog(Name::Duplicate, cx);
        }
        let bin = egui::RichText::new(tr("Delete")).color(Palette::get().danger);
        let delete = right.add_enabled_ui(deletable, |ui| {
            kit::wide_button(ui, bin, kit::Button::Normal)
        });
        let comes_with_it = tr("A vehicle that comes with CabBridge cannot be deleted");
        let delete = delete.inner.on_disabled_hover_text(comes_with_it);
        if delete.clicked() {
            editor.ask_delete();
        }
    });
}

/// The same for one that comes with the app and was changed.
fn changed_actions(ui: &mut Ui, editor: &mut Editor, cx: &Cx<'_>) {
    if kit::wide_button(ui, tr("Duplicate"), kit::Button::Normal).clicked() {
        editor.name_dialog(Name::Duplicate, cx);
    }
    ui.add_space(4.0);
    if kit::wide_button(ui, tr("Restore original"), kit::Button::Normal).clicked() {
        editor.ask_delete();
    }
}

fn profile_row(ui: &mut Ui, s: &ProfileSummary, marks: Marks) -> Response {
    let mut detail = s.name.clone();
    if marks.active {
        detail = format!("{} · {detail}", tr("Active"));
    }
    if s.changed {
        detail += "\n";
        detail += tr("Changed by you, so updates of CabBridge leave it as it is.");
    }
    let row = Row {
        detail: Some(&detail).filter(|d| !d.is_empty()).map(String::as_str),
        lines: 6,
        chosen: marks.chosen,
        ..Row::new(s.title())
    };
    let row = row.show(ui).response;
    if s.description.is_empty() {
        row
    } else {
        row.on_hover_text(&s.description)
    }
}
