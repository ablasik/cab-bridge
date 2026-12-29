//! The list of the vehicles.

use dragon_bridge::commands::profile;
use dragon_bridge::models::{ControllerProfile, KNOB_AXIS, ProfileSummary};
use dragon_bridge_ui as kit;
use egui::{Align2, FontId, Response, RichText, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use egui_lucide::Lucide;

use crate::i18n::tr;
use crate::page::{Content, Cx, Page};
use crate::widgets::{self, Marks, Panels, eyebrow, heading, icon, note, split_panel};
use dragon_bridge_ui::Palette;

const INSET: f32 = 28.0;

/// What waits for the answer about the unsaved changes of the active vehicle.
enum Then {
    Use(String),
    Edit(Option<String>),
}

/// The counts of the chosen vehicle, kept until another one or another language is chosen.
struct Detail {
    name: String,
    language: &'static str,
    profile: Option<ControllerProfile>,
}

#[derive(Default)]
pub struct Vehicles {
    query: String,
    chosen: Option<String>,
    detail: Option<Detail>,
    pending: Option<Then>,
}

impl Content for Vehicles {
    fn open(&mut self, cx: &mut Cx<'_>) {
        *self = Self::default();
        cx.link.reload_profiles();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let p = Palette::get();
        let Panels {
            page: list,
            side: right,
        } = split_panel(ui.max_rect().expand(INSET));
        ui.painter().rect_filled(list, 0.0, p.page);
        ui.painter()
            .vline(right.left(), right.y_range(), Stroke::new(1.0, p.line));

        let needle = self.query.trim().to_lowercase();
        let visible: Vec<&ProfileSummary> =
            cx.v.profiles
                .iter()
                .filter(|s| {
                    let text = format!("{} {} {}", s.name, s.locomotive, s.description);
                    text.to_lowercase().contains(&needle)
                })
                .collect();
        let active = cx.v.profile.as_ref().map(|a| a.name.clone());
        let wanted = self.chosen.clone().or_else(|| active.clone());
        let chosen = visible
            .iter()
            .find(|s| Some(&s.name) == wanted.as_ref())
            .or_else(|| visible.first())
            .map(|s| (*s).clone());

        ui.scope_builder(UiBuilder::new().max_rect(list.shrink(INSET)), |ui| {
            let listed = Listed {
                visible: &visible,
                chosen: chosen.as_ref(),
                active: active.as_deref(),
            };
            self.list(ui, cx, &listed);
        });
        ui.scope_builder(UiBuilder::new().max_rect(right.shrink(INSET)), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("vehicle")
                .auto_shrink(false)
                .show(ui, |ui| {
                    if let Some(chosen) = chosen {
                        self.inspector(ui, cx, &chosen, active.as_deref());
                    }
                });
        });
        self.question(ui, cx);
    }
}

/// The vehicles that the search left, with the chosen and the driving one.
struct Listed<'a> {
    visible: &'a [&'a ProfileSummary],
    chosen: Option<&'a ProfileSummary>,
    active: Option<&'a str>,
}

impl Vehicles {
    fn list(&mut self, ui: &mut Ui, cx: &mut Cx<'_>, listed: &Listed<'_>) {
        let &Listed {
            visible,
            chosen,
            active,
        } = listed;
        let p = Palette::get();
        ui.label(
            RichText::new(tr("Vehicles"))
                .font(heading(34.0))
                .color(p.ink),
        );
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let add = tr("Add a vehicle");
            let text = ui
                .painter()
                .layout_no_wrap(add.into(), heading(14.0), p.ink);
            let width = ui.available_width() - text.size().x - 20.0;
            ui.allocate_ui(vec2(width, 30.0), |ui| {
                let hint = tr("Find a vehicle");
                let field = kit::text_field(ui, &mut self.query, hint);
                field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, hint));
            });
            if kit::button(ui, add, kit::Button::Normal).clicked() {
                self.ask(cx, Then::Edit(None));
            }
        });
        ui.add_space(12.0);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for s in visible {
                    let marks = Marks {
                        chosen: chosen.is_some_and(|c| c.name == s.name),
                        active: active == Some(&s.name),
                    };
                    if vehicle_row(ui, s, marks).clicked() {
                        self.chosen = Some(s.name.clone());
                        // The panel beside the list is laid out from the choice of the frame before.
                        ui.ctx().request_repaint();
                    }
                }
                if chosen.is_none() {
                    ui.add_space(16.0);
                    note(ui, tr("No matching vehicles"));
                }
            });
    }

    fn inspector(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx<'_>,
        chosen: &ProfileSummary,
        active: Option<&str>,
    ) {
        let current = active == Some(&chosen.name);
        eyebrow(ui, tr("Vehicle profile"));
        widgets::title(ui, chosen.title());
        ui.add_space(6.0);
        note(ui, &chosen.description);
        ui.add_space(8.0);
        let data = if current {
            cx.v.profile.as_ref()
        } else {
            self.load(cx, &chosen.name)
        };
        if let Some(data) = data {
            let levers = data.axes.iter().filter(|a| a.index != KNOB_AXIS).count();
            for (label, count) in [
                (tr("Levers"), levers),
                (tr("Buttons"), data.buttons.len()),
                (tr("Button lights"), data.leds.len()),
                (tr("Screen"), data.screen_controls.len()),
            ] {
                count_row(ui, label, count);
            }
        }
        ui.add_space(24.0);
        let label = if current {
            tr("Back to desk")
        } else {
            tr("Use this profile")
        };
        if wide(ui, Lucide::Check, label, kit::Button::Primary).clicked() {
            if current {
                cx.nav.go(Page::Desk);
            } else {
                self.ask(cx, Then::Use(chosen.name.clone()));
            }
        }
        ui.add_space(4.0);
        if wide(
            ui,
            Lucide::FilePenLine,
            tr("Profile editor"),
            kit::Button::Normal,
        )
        .clicked()
        {
            self.ask(cx, Then::Edit(Some(chosen.name.clone())));
        }
    }

    fn load(&mut self, cx: &mut Cx<'_>, name: &str) -> Option<&ControllerProfile> {
        let language = dragon_bridge_ui::text::language();
        let known = |d: &Detail| d.name == name && d.language == language;
        if !self.detail.as_ref().is_some_and(known) {
            let loaded = profile::load_profile(name, cx.link.bridge());
            let profile = loaded.map_err(|e| cx.nav.fail(&e)).ok();
            self.detail = Some(Detail {
                name: name.to_owned(),
                language,
                profile,
            });
        }
        self.detail.as_ref()?.profile.as_ref()
    }

    /// Another vehicle or the editor would leave the changes of the active one behind.
    fn ask(&mut self, cx: &mut Cx<'_>, then: Then) {
        if cx.draft.dirty() {
            self.pending = Some(then);
        } else {
            go(cx, then);
        }
    }

    fn question(&mut self, ui: &Ui, cx: &mut Cx<'_>) {
        if self.pending.is_none() {
            return;
        }
        let Some(yes) = widgets::ask_to_discard(ui.ctx()) else {
            return;
        };
        if let Some(then) = self.pending.take().filter(|_| yes) {
            cx.draft.discard();
            go(cx, then);
        }
    }
}

fn go(cx: &mut Cx<'_>, then: Then) {
    match then {
        Then::Use(name) => {
            cx.link.choose_vehicle(name);
            cx.nav.go(Page::Desk);
        }
        Then::Edit(name) => cx.nav.open_editor(name),
    }
}

fn vehicle_row(ui: &mut Ui, s: &ProfileSummary, marks: Marks) -> Response {
    let Marks {
        chosen: selected,
        active,
    } = marks;
    let p = Palette::get();
    let name = s.title();
    let detail = if s.description.is_empty() {
        &s.name
    } else {
        &s.description
    };
    let width = ui.available_width();
    let end = if active { 140.0 } else { 40.0 };
    let mut job = egui::text::LayoutJob::simple(
        detail.clone(),
        FontId::proportional(13.0),
        p.dim,
        width - 50.0 - end,
    );
    job.wrap.max_rows = 2;
    let detail = ui.painter().layout_job(job);
    let height = (detail.size().y + 58.0).max(76.0);
    let (rect, row) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    row.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, name));
    if selected || row.hovered() || row.has_focus() {
        ui.painter().rect_filled(rect, 4.0, p.hover);
    }
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, p.line));
    let y = rect.center().y;
    icon(
        ui,
        Lucide::TrainFront,
        pos2(rect.left() + 27.0, y),
        22.0,
        p.dim,
    );
    let top = y - f32::midpoint(detail.size().y, 22.0);
    ui.painter().text(
        pos2(rect.left() + 50.0, top),
        Align2::LEFT_TOP,
        name,
        heading(15.0),
        if selected { p.primary } else { p.ink },
    );
    ui.painter()
        .galley(pos2(rect.left() + 50.0, top + 22.0), detail, p.dim);
    icon(
        ui,
        Lucide::ChevronRight,
        pos2(rect.right() - 24.0, y),
        16.0,
        p.dim,
    );
    if active {
        let text = ui.painter().text(
            pos2(rect.right() - 44.0, y),
            Align2::RIGHT_CENTER,
            tr("Active"),
            heading(14.0),
            p.success,
        );
        icon(
            ui,
            Lucide::Check,
            pos2(text.left() - 12.0, y),
            16.0,
            p.success,
        );
    }
    row
}

fn count_row(ui: &mut Ui, label: &str, count: usize) {
    let p = Palette::get();
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
    let text = format!("{label}: {count}");
    row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, p.line));
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        label,
        heading(15.0),
        p.ink,
    );
    ui.painter().text(
        rect.right_center(),
        Align2::RIGHT_CENTER,
        count,
        FontId::proportional(15.0),
        p.ink,
    );
}

/// A button across the panel with an icon.
fn wide(ui: &mut Ui, picture: Lucide, label: &str, kind: kit::Button) -> Response {
    kit::wide_button(ui, (kit::icon(picture, 16.0, kind.ink()), label), kind)
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable as _;

    use super::*;
    use crate::editor::tests::Own;
    use crate::testing::{Language, picture};

    const OTHER: &str = "CD 163";

    fn listed(language: Language, name: &str) -> Own {
        let mut own = Own::new(language, name);
        own.window.state_mut().nav.go(Page::Vehicles);
        own.until(|w| !w.state().link.view().profiles.is_empty());
        own
    }

    #[test]
    fn a_vehicle_is_found_and_taken_after_its_unsaved_changes_are_given_up() {
        let mut own = listed(Language::English, "take");
        own.window.get_by_label("Back to desk");
        picture(&mut own.window, "vehicles-light");
        let app = own.window.state_mut();
        let v = app.link.view();
        app.draft.change(&v, |p| p.locomotive = "Shared".into());
        own.click(OTHER);
        own.click("Use this profile");
        own.click("Cancel");
        assert!(own.window.state().draft.dirty());
        own.click("Use this profile");
        own.click("Discard");
        assert_eq!(own.window.state().nav.page, Page::Desk);
        assert!(!own.window.state().draft.dirty());
        own.until(|w| {
            let active = w.state().link.view().profile;
            active.is_some_and(|p| p.name == "cd163-desk")
        });
    }

    #[test]
    fn the_search_narrows_the_list_and_the_editor_opens_what_is_chosen() {
        let mut own = listed(Language::English, "find");
        own.window.get_by_label("Find a vehicle").focus();
        own.window.run_steps(8);
        own.window.get_by_label("Find a vehicle").type_text("zzz");
        own.window.run_steps(8);
        own.window.get_by_label("No matching vehicles");
        assert!(own.window.query_by_label(OTHER).is_none());
        own.window.state_mut().nav.go(Page::Vehicles);
        own.window.run_steps(8);
        own.click("Profile editor");
        assert_eq!(own.window.state().nav.page, Page::Editor);
        assert_eq!(
            own.window.state().nav.edited.as_deref(),
            Some("impuls2-desk")
        );
    }

    #[test]
    fn pictures_of_the_list() {
        let mut own = listed(Language::Polish, "list");
        for (theme, name) in [
            (crate::prefs::Theme::Light, "light"),
            (crate::prefs::Theme::Dark, "dark"),
        ] {
            own.window.state_mut().prefs.values.theme = theme;
            for size in [[1600.0, 1000.0], [1024.0, 600.0]] {
                own.window.set_size(size.into());
                own.window.run_steps(8);
                picture(&mut own.window, &format!("vehicles-pl-{name}-{}", size[0]));
            }
        }
    }
}
