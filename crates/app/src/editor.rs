//! The profile editor. It works on a profile of its own, not on the shared draft of the desk pages.

#[path = "editor_axes.rs"]
mod axes;
#[path = "editor_buttons.rs"]
mod buttons;
#[path = "editor_fields.rs"]
mod fields;
#[path = "editor_gauges.rs"]
mod gauges;
#[path = "editor_general.rs"]
mod general;
#[path = "editor_leds.rs"]
mod leds;
#[path = "editor_screen.rs"]
mod screen;
#[path = "editor_sidebar.rs"]
mod sidebar;
#[path = "editor_toolbar.rs"]
mod toolbar;

use crate::i18n::Value;
use cab_bridge::commands::profile;
use cab_bridge::models::{ControllerProfile, ProfileSummary};
use cab_bridge_ui as kit;
use egui::{Key, Modifiers, Stroke, Ui, UiBuilder};

use crate::i18n::{self, tr};
use crate::page::{Content, Cx, Page};
use crate::widgets::{self};
use cab_bridge_ui::Choice;
use cab_bridge_ui::Palette;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Tab {
    #[default]
    General,
    Axes,
    Buttons,
    Leds,
    Gauges,
    Screen,
}

/// What to do next, once the question about changes that would get lost is answered.
#[derive(Clone, Debug)]
enum Then {
    New,
    Select(String),
    Duplicate(String),
    Activate,
    Save,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Name {
    SaveAs,
    Duplicate,
}

enum Dialog {
    /// The changes of the editor would get lost.
    Leave(Then),
    /// Those of the desk pages would.
    Discard(Then),
    Delete,
    Name(Name, String),
}

#[derive(Default)]
pub struct Editor {
    /// The name the draft was loaded or saved with. None for a new one.
    selected: Option<String>,
    draft: Option<ControllerProfile>,
    dirty: bool,
    tab: Tab,
    /// The opened entry of the list on the tab.
    open: Option<usize>,
    faults_open: bool,
    dialog: Option<Dialog>,
}

fn empty_profile(game: &str) -> ControllerProfile {
    ControllerProfile {
        name: String::new(),
        game: game.into(),
        language: cab_bridge_ui::text::language().into(),
        version: "1.0".into(),
        description: String::new(),
        locomotive: String::new(),
        axes: Vec::new(),
        buttons: Vec::new(),
        functions: Vec::new(),
        leds: Vec::new(),
        gauges: Vec::new(),
        screen_controls: Vec::new(),
        translations: std::collections::BTreeMap::default(),
    }
}

impl Content for Editor {
    fn open(&mut self, cx: &mut Cx<'_>) {
        *self = Self::default();
        cx.link.reload_profiles();
        let then = cx.nav.edited.clone().map_or(Then::New, Then::Select);
        self.run(cx, then);
    }

    fn dirty(&self) -> bool {
        self.dirty && self.draft.is_some()
    }

    fn discard(&mut self) {
        self.dirty = false;
        self.draft = None;
    }

    fn save(&mut self, cx: &mut Cx<'_>) -> bool {
        if self.dirty() && self.dialog.is_none() {
            self.request(cx, Then::Save);
        }
        // Ctrl+S here never saves the changes of the desk pages.
        true
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        // The names follow the language, also with unsaved changes.
        let language = cab_bridge_ui::text::language();
        self.draft = self.draft.take().map(|d| d.localized(language));
        if self.dialog.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N)) {
            self.request(cx, Then::New);
        }

        if toolbar::show(ui, self, cx) {
            cx.nav.go(Page::Vehicles);
        }
        let rest = ui.available_rect_before_wrap();
        let width = (rest.width() * 0.21).clamp(210.0, 300.0);
        let (side, main) = rest.split_left_right_at_x(rest.left() + width);
        let line = Stroke::new(1.0, Palette::get().line);
        ui.painter()
            .vline(side.right() + 16.0, side.y_range(), line);
        ui.scope_builder(UiBuilder::new().max_rect(side).id_salt("sidebar"), |ui| {
            sidebar::show(ui, self, cx);
        });
        let main = main.with_min_x(main.left() + 32.0);
        ui.scope_builder(UiBuilder::new().max_rect(main).id_salt("form"), |ui| {
            self.form(ui);
        });
        self.dialogs(ui, cx);
    }
}

impl Editor {
    fn form(&mut self, ui: &mut Ui) {
        if self.draft.is_none() {
            let hint = tr("Pick a vehicle from the list, or create one with the plus button.");
            kit::title(ui, tr("No vehicle selected"), Some(hint));
            return;
        }
        let tabs = [
            Choice::new(Tab::General, tr("General")),
            Choice::new(Tab::Axes, tr("Axes")),
            Choice::new(Tab::Buttons, tr("Buttons")),
            Choice::new(Tab::Leds, tr("LEDs")),
            Choice::new(Tab::Gauges, tr("Gauges")),
            Choice::new(Tab::Screen, tr("Screen")),
        ];
        if kit::segmented(ui, &mut self.tab, &tabs) {
            self.open = None;
        }
        ui.add_space(12.0);
        let Some(draft) = &mut self.draft else { return };
        let faults = profile::validate_profile(draft);
        toolbar::validation(ui, &mut self.faults_open, &faults);
        kit::scroll(ui, (&self.selected, self.tab), |ui| {
            // Whatever a tab changes in any way counts.
            let before = serde_json::to_string(draft).ok();
            match self.tab {
                Tab::General => general::show(ui, draft),
                Tab::Axes => axes::show(ui, draft, &mut self.open),
                Tab::Buttons => buttons::show(ui, draft, &mut self.open),
                Tab::Leds => leds::show(ui, draft),
                Tab::Gauges => gauges::show(ui, draft, &mut self.open),
                Tab::Screen => screen::show(ui, draft),
            }
            if before != serde_json::to_string(draft).ok() {
                self.dirty = true;
                ui.ctx().request_repaint();
            }
        });
    }

    /// Does it, or asks first when changes of the editor or of the desk pages would get lost.
    fn request(&mut self, cx: &mut Cx<'_>, then: Then) {
        let own = self.dirty() && matches!(then, Then::New | Then::Select(_) | Then::Duplicate(_));
        if own {
            self.dialog = Some(Dialog::Leave(then));
        } else if self.changes_active(cx, &then) && cx.draft.dirty() {
            self.dialog = Some(Dialog::Discard(then));
        } else {
            self.run(cx, then);
        }
    }

    fn changes_active(&self, cx: &Cx<'_>, then: &Then) -> bool {
        let active = cx.v.profile.as_ref().map(|a| &a.name);
        match then {
            Then::Activate => true,
            Then::Save | Then::Delete => active.is_some() && active == self.selected.as_ref(),
            Then::New | Then::Select(_) | Then::Duplicate(_) => false,
        }
    }

    fn run(&mut self, cx: &mut Cx<'_>, then: Then) {
        let bridge = cx.link.bridge();
        match then {
            Then::New => {
                self.show_profile(None, empty_profile(&cx.v.chosen_game.id));
                self.dirty = true;
            }
            Then::Select(name) => match profile::load_profile(&name, bridge) {
                Ok(loaded) => self.show_profile(Some(name), loaded),
                Err(e) => cx.nav.fail(&e),
            },
            Then::Duplicate(new) => {
                let Some(source) = self.selected.clone() else {
                    return;
                };
                match profile::duplicate_profile(&source, new.clone(), bridge) {
                    Ok(copy) => {
                        let tab = self.tab;
                        self.show_profile(Some(new.clone()), copy);
                        self.tab = tab;
                        cx.link.reload_profiles();
                        say(cx, r#"Duplicated as "{name}""#, &new);
                    }
                    Err(e) => cx.nav.fail(&e),
                }
            }
            Then::Activate => {
                let Some(name) = self.selected.clone() else {
                    return;
                };
                cx.link.choose_vehicle(name.clone());
                say(cx, r#"Now in use: "{name}""#, &name);
            }
            Then::Save => self.store(cx, None),
            Then::Delete => {
                let Some(name) = self.selected.clone() else {
                    return;
                };
                let active = cx.v.profile.as_ref().is_some_and(|a| a.name == name);
                let changed = self.is_changed(cx);
                match profile::delete_profile(&name, bridge) {
                    Ok(()) => {
                        (self.selected, self.draft, self.dirty) = (None, None, false);
                        if active {
                            // Reads the active vehicle again, together with the list.
                            cx.link.set_language(cx.prefs.language());
                        } else {
                            cx.link.reload_profiles();
                        }
                        if changed {
                            say(cx, r#"The original of "{name}" is back"#, &name);
                            self.run(cx, Then::Select(name));
                        } else {
                            say(cx, r#"Deleted "{name}""#, &name);
                        }
                    }
                    Err(e) => cx.nav.fail(&e),
                }
            }
        }
    }

    fn show_profile(&mut self, selected: Option<String>, profile: ControllerProfile) {
        (self.selected, self.draft, self.dirty) = (selected, Some(profile), false);
        (self.tab, self.open) = (Tab::General, None);
    }

    /// Saves the draft, or a copy of it under `new`. A saved active vehicle is activated again.
    fn store(&mut self, cx: &mut Cx<'_>, new: Option<&str>) {
        let Some(mut data) = self.draft.clone() else {
            return;
        };
        let original = match new {
            Some(name) => {
                name.clone_into(&mut data.name);
                None
            }
            None => self.selected.clone(),
        };
        if let Err(e) = profile::save_profile(data.clone(), original.clone(), cx.link.bridge()) {
            return cx.nav.fail(&e);
        }
        let name = data.name.clone();
        let active = cx.v.profile.as_ref().map(|a| &a.name);
        if original.is_some() && active == original.as_ref() {
            cx.link.drive_with(data.clone());
        }
        if let (Some(copy), Some(source)) = (new, &self.selected) {
            profile::copy_stops(source, copy, cx.link.bridge());
        }
        cx.link.reload_profiles();
        (self.selected, self.draft, self.dirty) = (Some(name.clone()), Some(data), false);
        if new.is_some() {
            say(cx, r#"Saved as "{name}""#, &name);
        } else {
            say(cx, r#"Saved "{name}""#, &name);
        }
    }

    fn revert(&mut self, cx: &mut Cx<'_>) {
        let Some(name) = self.selected.clone() else {
            return;
        };
        match profile::load_profile(&name, cx.link.bridge()) {
            Ok(loaded) => (self.draft, self.dirty, self.open) = (Some(loaded), false, None),
            Err(e) => cx.nav.fail(&e),
        }
    }

    fn import(&mut self, cx: &mut Cx<'_>) {
        let dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
        let Some(path) = dialog.pick_file() else {
            return;
        };
        self.import_from(cx, &path);
    }

    fn import_from(&mut self, cx: &mut Cx<'_>, path: &std::path::Path) {
        let path = path.to_string_lossy().into_owned();
        match profile::import_profile(&path, cx.link.bridge()) {
            Ok(imported) => {
                cx.link.reload_profiles();
                say(cx, r#"Imported "{name}""#, &imported.name);
                self.request(cx, Then::Select(imported.name));
            }
            Err(e) => cx.nav.fail(&e),
        }
    }

    fn export(&self, cx: &mut Cx<'_>) {
        let Some(name) = self.selected.clone() else {
            return;
        };
        let dialog = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name(format!("{name}.json"));
        let Some(path) = dialog.save_file() else {
            return;
        };
        let path = path.to_string_lossy().into_owned();
        match profile::export_profile(&name, &path, cx.link.bridge()) {
            Ok(()) => say(cx, r#"Exported "{name}""#, &name),
            Err(e) => cx.nav.fail(&e),
        }
    }

    fn name_dialog(&mut self, name: Name) {
        self.dialog = Some(Dialog::Name(name, String::new()));
    }

    fn ask_delete(&mut self) {
        self.dialog = Some(Dialog::Delete);
    }

    /// The selected one comes with the app and was changed: without the changes the original is back.
    fn is_changed(&self, cx: &Cx<'_>) -> bool {
        let selected = |s: &ProfileSummary| s.changed && Some(&s.name) == self.selected.as_ref();
        cx.v.profiles.iter().any(selected)
    }

    fn dialogs(&mut self, ui: &Ui, cx: &mut Cx<'_>) {
        match self.dialog.take() {
            None => {}
            Some(Dialog::Leave(then)) => match widgets::ask_to_save(ui.ctx()) {
                None => self.dialog = Some(Dialog::Leave(then)),
                Some(kit::Unsaved::Stay) => {}
                Some(kit::Unsaved::Discard) => self.run(cx, then),
                Some(kit::Unsaved::Save) => {
                    self.store(cx, None);
                    if !self.dirty() {
                        self.run(cx, then);
                    }
                }
            },
            Some(Dialog::Discard(then)) => match widgets::ask_to_discard(ui.ctx()) {
                None => self.dialog = Some(Dialog::Discard(then)),
                Some(false) => {}
                Some(true) => {
                    if self.changes_active(cx, &then) {
                        cx.draft.discard();
                    }
                    self.run(cx, then);
                }
            },
            Some(Dialog::Delete) => {
                let name = self.selected.clone().unwrap_or_default();
                let name = [Value::new("name", &name)];
                let answer = if self.is_changed(cx) {
                    let title = i18n::format(r#"Bring back the original of "{name}"?"#, &name);
                    let text =
                        tr("Your changes to this vehicle are deleted. This cannot be undone.");
                    kit::ask(ui.ctx(), &title, text, tr("Restore original"))
                } else {
                    let title = i18n::format(r#"Delete "{name}"?"#, &name);
                    kit::ask(ui.ctx(), &title, tr("This cannot be undone."), tr("Delete"))
                };
                match answer {
                    None => self.dialog = Some(Dialog::Delete),
                    Some(false) => {}
                    Some(true) => self.request(cx, Then::Delete),
                }
            }
            Some(Dialog::Name(kind, typed)) => self.ask_name(ui, cx, kind, typed),
        }
    }

    fn ask_name(&mut self, ui: &Ui, cx: &mut Cx<'_>, kind: Name, mut typed: String) {
        let (title, yes) = match kind {
            Name::SaveAs => (tr("Save As"), tr("Save")),
            Name::Duplicate => (tr("Duplicate the vehicle"), tr("Duplicate")),
        };
        let shown = kit::dialog(ui.ctx(), egui::Id::unique("profile-name"), 380.0, |ui| {
            kit::title(ui, title, None);
            let hint = tr("Name of the new vehicle");
            let field = kit::form::text(ui, &mut typed, hint, None);
            field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, hint));
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if !field.lost_focus() && ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                let named = !typed.trim().is_empty();
                let agreed = ui
                    .add_enabled_ui(named, |ui| kit::button(ui, yes, kit::Button::Primary))
                    .inner
                    .clicked()
                    || entered && named;
                let refused = kit::button(ui, tr("Cancel"), kit::Button::Normal).clicked();
                (agreed, refused)
            })
            .inner
        });
        let (agreed, refused) = shown.inner;
        if agreed {
            let name = typed.trim().to_owned();
            match kind {
                Name::SaveAs => self.store(cx, Some(&name)),
                Name::Duplicate => self.request(cx, Then::Duplicate(name)),
            }
        } else if !refused && !shown.closed {
            self.dialog = Some(Dialog::Name(kind, typed));
        }
    }
}

fn say(cx: &mut Cx<'_>, pattern: &str, name: &str) {
    cx.nav
        .say(i18n::format(pattern, &[Value::new("name", name)]));
}

#[cfg(test)]
#[path = "editor_tests.rs"]
pub(crate) mod tests;
