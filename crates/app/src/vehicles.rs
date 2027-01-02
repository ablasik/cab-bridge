//! The list of the vehicles.

use cab_bridge::commands::profile;
use cab_bridge::models::{ControllerProfile, KNOB_AXIS, ProfileSummary};
use cab_bridge_ui as kit;
use egui::{Response, Ui};
use egui_lucide::Lucide;

use crate::i18n::tr;
use crate::page::{Content, Cx, Page};
use crate::sketch;
use crate::widgets::{self, Marks};
use cab_bridge_ui::Palette;
use cab_bridge_ui::{INSET, note};

/// The height of a sketch in the list.
const SKETCH: f32 = 28.0;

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
    /// The editor was opened from here.
    edits: bool,
    query: String,
    chosen: Option<String>,
    detail: Option<Detail>,
    pending: Option<Then>,
}

impl Content for Vehicles {
    fn open(&mut self, cx: &mut Cx<'_>) {
        // Back from the editor the search and the choice are as they were. The vehicle may have changed there.
        if std::mem::take(&mut self.edits) {
            (self.detail, self.pending) = (None, None);
        } else {
            *self = Self::default();
        }
        cx.link.reload_profiles();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let kit::Panels { page, side } = kit::page(ui, ui.max_rect().expand(INSET));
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

        kit::column(ui, page, "vehicles", |ui| {
            let listed = Listed {
                visible: &visible,
                chosen: chosen.as_ref(),
                active: active.as_deref(),
            };
            self.list(ui, cx, &listed);
        });
        kit::column(ui, side, "vehicle", |ui| {
            kit::scroll(ui, "vehicle", |ui| {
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
        kit::page_title(ui, tr("Vehicles"), None);
        let add = kit::beside(
            ui,
            |ui| kit::button(ui, tr("Add a vehicle"), kit::Button::Normal),
            |ui| {
                let hint = tr("Find a vehicle");
                let field = kit::text_field(ui, &mut self.query, hint);
                field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, hint));
            },
        );
        if add.clicked() {
            self.ask(cx, Then::Edit(None));
        }
        ui.add_space(12.0);
        kit::scroll(ui, "list", |ui| {
            for s in visible {
                let marks = Marks {
                    chosen: chosen.is_some_and(|c| c.name == s.name),
                    active: active == Some(&s.name),
                };
                // Two profiles of one vehicle: the file tells them apart.
                let same = visible.iter().filter(|o| o.title() == s.title()).count() > 1;
                let detail = same.then_some(s.name.as_str());
                let row = vehicle_row(ui, s, detail, marks);
                if row.double_clicked() && !marks.active {
                    self.ask(cx, Then::Use(s.name.clone()));
                }
                if row.clicked() {
                    self.chosen = Some(s.name.clone());
                    // The panel beside the list is laid out from the choice made in the previous frame.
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
        let about = Some(chosen.description.as_str()).filter(|d| !d.is_empty());
        kit::title(ui, chosen.title(), about);
        if chosen.changed {
            note(
                ui,
                tr("Changed by you, so updates of CabBridge leave it as it is."),
            );
            ui.add_space(8.0);
        }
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
                (tr("Button lamps"), data.leds.len()),
                (tr("Screen"), data.screen_controls.len()),
            ] {
                kit::count_row(ui, label, count);
            }
            let plates: Vec<_> = data
                .axes
                .iter()
                .filter_map(|a| a.plate.as_deref())
                .filter(|p| !p.is_empty())
                .collect();
            if !plates.is_empty() {
                kit::count_row(ui, tr("Scale plates"), plates.join(", "));
            }
        }
        ui.add_space(16.0);
        if !current {
            let label = tr("Use this vehicle");
            if kit::wide_action(ui, Lucide::Check, label, kit::Button::Primary).clicked() {
                self.ask(cx, Then::Use(chosen.name.clone()));
            }
            ui.add_space(4.0);
        }
        if kit::wide_action(
            ui,
            Lucide::FilePenLine,
            tr("Vehicle editor"),
            kit::Button::Normal,
        )
        .clicked()
        {
            self.ask(cx, Then::Edit(Some(chosen.name.clone())));
        }
    }

    fn load(&mut self, cx: &mut Cx<'_>, name: &str) -> Option<&ControllerProfile> {
        let language = cab_bridge_ui::text::language();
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
        self.edits = matches!(then, Then::Edit(Some(_)));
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
        let Some(answer) = widgets::ask_to_save(ui.ctx()) else {
            return;
        };
        match answer {
            kit::Unsaved::Stay => {}
            kit::Unsaved::Discard => cx.draft.discard(),
            kit::Unsaved::Save => {
                if let Err(e) = cx.draft.save(cx.link) {
                    cx.nav.fail(&e);
                }
            }
        }
        if let Some(then) = self.pending.take().filter(|_| !cx.draft.dirty()) {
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

fn vehicle_row(ui: &mut Ui, s: &ProfileSummary, detail: Option<&str>, marks: Marks) -> Response {
    let picture = s.picture.as_deref();
    let size = egui::vec2(SKETCH * sketch::RATIO, SKETCH);
    let row = kit::Row {
        picture: (!sketch::exists(picture)).then_some(Lucide::TrainFront),
        start: size.x + 12.0,
        detail,
        chosen: marks.chosen,
        ..kit::Row::new(s.title())
    };
    let active = kit::Value {
        text: tr("Active"),
        picture: Some(Lucide::Check),
        color: Palette::get().success,
    };
    let response = kit::link_row(ui, &row, marks.active.then_some(&active));
    let at = egui::pos2(
        response.rect.left(),
        response.rect.center().y - size.y / 2.0,
    );
    sketch::paint(ui, egui::Rect::from_min_size(at, size), picture);
    response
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
    fn a_double_click_takes_a_vehicle_and_the_search_stays() {
        let mut own = listed(Language::English, "double");
        let search = "Find a vehicle";
        own.window.get_by_label(search).focus();
        own.window.run_steps(8);
        own.window.get_by_label(search).type_text("163");
        own.window.run_steps(8);
        own.click("Vehicle editor");
        own.window.state_mut().nav.go(Page::Vehicles);
        own.window.run_steps(8);
        assert_eq!(own.window.state().pages.vehicles.query, "163");
        let at = own
            .window
            .get_by_role_and_label(egui::Role::Button, OTHER)
            .rect()
            .center();
        own.window.hover_at(at);
        own.window.run_steps(2);
        // In one frame: a frame of the test takes as long as two slow clicks.
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let clicks = [true, false, true, false].map(button);
        own.window.input_mut().events.extend(clicks);
        own.window.run_steps(8);
        assert_eq!(own.window.state().nav.page, Page::Desk);
        own.until(|w| {
            let active = w.state().link.view().profile;
            active.is_some_and(|p| p.name == "cd163-desk")
        });
    }

    #[test]
    fn a_vehicle_names_its_scale_plates() {
        let mut own = listed(Language::English, "plates");
        own.click(OTHER);
        own.window.get_by_label("Scale plates: N14, N19");
        picture(&mut own.window, "vehicle-plates");
    }

    #[test]
    fn a_vehicle_is_found_and_taken_after_its_unsaved_changes_are_given_up() {
        let mut own = listed(Language::English, "take");
        assert!(own.window.query_by_label("Use this vehicle").is_none());
        picture(&mut own.window, "vehicles-light");
        let app = own.window.state_mut();
        let v = app.link.view();
        app.draft.change(&v, |p| p.locomotive = "Shared".into());
        own.click(OTHER);
        own.click("Use this vehicle");
        own.click("Cancel");
        assert!(own.window.state().draft.dirty());
        own.click("Use this vehicle");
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
        own.click("Vehicle editor");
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
