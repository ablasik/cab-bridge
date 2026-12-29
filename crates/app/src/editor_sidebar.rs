//! The profiles beside the form, what can be done with one, and the sections of the chosen one.

use dragon_bridge::models::ProfileSummary;
use dragon_bridge_ui as kit;
use egui::{Align2, FontId, Response, Sense, Ui, pos2, vec2};
use egui_lucide::Lucide;

use super::fields::icon_button;
use super::{Editor, Name, Tab, Then};
use crate::i18n::tr;
use crate::page::{Cx, Page};
use crate::widgets::Marks;
use crate::widgets::{heading, note};
use dragon_bridge_ui::Palette;

const SECTION: f32 = 29.0;

pub fn show(ui: &mut Ui, editor: &mut Editor, cx: &mut Cx<'_>) {
    if kit::button(
        ui,
        (
            kit::icon(Lucide::ArrowLeft, 15.0, Palette::get().ink),
            tr("Vehicles"),
        ),
        kit::Button::Ghost,
    )
    .clicked()
    {
        cx.nav.go(Page::Vehicles);
    }
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(tr("Profiles"))
                .font(heading(14.0))
                .color(Palette::get().ink),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, Lucide::FolderInput, tr("Import profile")).clicked() {
                editor.import(cx);
            }
            if icon_button(ui, Lucide::Plus, tr("New profile"))
                .on_hover_text(tr("New profile (Ctrl+N)"))
                .clicked()
            {
                editor.request(cx, Then::New);
            }
        });
    });
    ui.separator();

    let actions = if editor.selected.is_some() { 46.0 } else { 0.0 };
    let sections = if editor.draft.is_some() {
        6.0 * (SECTION + 2.0) + 12.0
    } else {
        0.0
    };
    let room = (ui.available_height() - actions - sections).max(60.0);
    egui::ScrollArea::vertical()
        .id_salt("profiles")
        .max_height(room)
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let active = cx.v.profile.as_ref().map(|a| a.name.as_str());
            for s in &cx.v.profiles {
                let selected = editor.selected.as_ref() == Some(&s.name);
                let marks = Marks {
                    chosen: selected,
                    active: active == Some(&s.name),
                };
                if profile_row(ui, s, marks).clicked() {
                    editor.request(cx, Then::Select(s.name.clone()));
                }
            }
        });

    if editor.selected.is_some() {
        selected_actions(ui, editor);
    }
    if editor.draft.is_some() {
        ui.separator();
        section_list(ui, editor);
    }
}

/// What can be done with the selected profile.
fn selected_actions(ui: &mut Ui, editor: &mut Editor) {
    ui.separator();
    let size = vec2(ui.available_width(), 34.0);
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
    let (left, right) = row.split_left_right_at_fraction(0.5);
    let p = Palette::get();
    let copy = (kit::icon(Lucide::Copy, 14.0, p.ink), tr("Duplicate"));
    if kit::button_at(
        ui,
        "copy",
        left.shrink2(vec2(2.0, 0.0)),
        copy,
        kit::Button::Normal,
    )
    .clicked()
    {
        editor.name_dialog(Name::Duplicate);
    }
    let at = right.shrink2(vec2(2.0, 0.0));
    let bin = egui::RichText::new(tr("Delete")).color(p.danger);
    let bin = (kit::icon(Lucide::Trash, 14.0, p.danger), bin);
    if kit::button_at(ui, "delete", at, bin, kit::Button::Normal).clicked() {
        editor.ask_delete();
    }
}

fn profile_row(ui: &mut Ui, s: &ProfileSummary, marks: Marks) -> Response {
    let Marks {
        chosen: selected,
        active,
    } = marks;
    let p = Palette::get();
    let width = ui.available_width();
    let line = |text: &str, size: f32, rows: usize| {
        let font = FontId::proportional(size);
        let mut job = egui::text::LayoutJob::simple(text.into(), font, p.dim, width - 20.0);
        job.wrap.max_rows = rows;
        job
    };
    let mut lines = Vec::new();
    if !s.locomotive.is_empty() {
        lines.push(line(&s.locomotive, 12.0, 1));
    }
    if s.changed {
        let text = tr(
            "Changed by you, so updates of DragonBridge leave it as it is. Delete it to get the original back.",
        );
        lines.push(line(text, 11.0, 4));
    }
    if !s.description.is_empty() {
        lines.push(line(&s.description, 12.0, 1));
    }
    let lines: Vec<_> = lines
        .into_iter()
        .map(|job| ui.painter().layout_job(job))
        .collect();
    let height = 32.0 + lines.iter().map(|g| g.size().y + 2.0).sum::<f32>();
    let (rect, row) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    row.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &s.name));
    if selected || row.hovered() || row.has_focus() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    let right = if active {
        let at = pos2(rect.right() - 10.0, rect.top() + 16.0);
        let font = FontId::proportional(11.0);
        let text = ui
            .painter()
            .text(at, Align2::RIGHT_CENTER, tr("Active"), font, p.primary);
        text.left() - 6.0
    } else {
        rect.right() - 10.0
    };
    let mut job = egui::text::LayoutJob::simple_singleline(s.name.clone(), heading(14.0), p.ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(right - rect.left() - 10.0);
    let name = ui.painter().layout_job(job);
    ui.painter().galley(rect.min + vec2(10.0, 7.0), name, p.ink);
    let mut y = rect.top() + 27.0;
    for galley in lines {
        let height = galley.size().y;
        ui.painter()
            .galley(pos2(rect.left() + 10.0, y), galley, p.dim);
        y += height + 2.0;
    }
    row
}

fn section_list(ui: &mut Ui, editor: &mut Editor) {
    let p = Palette::get();
    let Some(d) = &editor.draft else { return };
    let sections = [
        (Tab::General, tr("General"), None),
        (Tab::Axes, tr("Axes"), Some(d.axes.len())),
        (Tab::Buttons, tr("Buttons"), Some(d.buttons.len())),
        (Tab::Leds, tr("LEDs"), Some(d.leds.len())),
        (Tab::Gauges, tr("Gauges"), Some(d.gauges.len())),
        (Tab::Screen, tr("Screen"), Some(d.screen_controls.len())),
    ];
    note(ui, tr("Profile sections"));
    ui.spacing_mut().item_spacing.y = 2.0;
    for (tab, label, count) in sections {
        let active = editor.tab == tab;
        let size = vec2(ui.available_width(), SECTION - 2.0);
        let (rect, row) = ui.allocate_exact_size(size, Sense::click());
        row.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
        if active || row.hovered() || row.has_focus() {
            ui.painter().rect_filled(rect, 6.0, p.hover);
        }
        ui.painter().text(
            rect.left_center() + vec2(10.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            heading(13.0),
            if active { p.ink } else { p.dim },
        );
        if let Some(count) = count {
            ui.painter().text(
                rect.right_center() - vec2(10.0, 0.0),
                Align2::RIGHT_CENTER,
                count,
                FontId::monospace(12.0),
                p.dim,
            );
        }
        if row.clicked() {
            editor.tab = tab;
            editor.open = None;
        }
    }
}
