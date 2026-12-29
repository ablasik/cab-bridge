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

use dragon_bridge::commands::profile;
use dragon_bridge::models::ControllerProfile;
use dragon_bridge_ui as kit;
use egui::{Key, Modifiers, Stroke, Ui, UiBuilder};

use crate::i18n::{self, tr};
use crate::page::{Content, Cx};
use crate::widgets::{self, note};
use dragon_bridge_ui::Palette;

const INSET: f32 = 28.0;
const PADDING: f32 = 20.0;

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

/// What may first have to ask about changes that would get lost.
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

fn empty_profile() -> ControllerProfile {
    ControllerProfile {
        name: String::new(),
        language: dragon_bridge_ui::text::language().into(),
        version: "1.0".into(),
        description: String::new(),
        locomotive: String::new(),
        axes: Vec::new(),
        buttons: Vec::new(),
        functions: Vec::new(),
        leds: Vec::new(),
        gauges: Vec::new(),
        screen_controls: Vec::new(),
        translations: Default::default(),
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
        if self.dirty() {
            self.request(cx, Then::Save);
        }
        // Ctrl+S here never saves the changes of the desk pages.
        true
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let p = Palette::get();
        // The names follow the language, also with unsaved changes.
        let language = dragon_bridge_ui::text::language();
        self.draft = self.draft.take().map(|d| d.localized(language));
        if self.dialog.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N)) {
            self.request(cx, Then::New);
        }

        let whole = ui.max_rect().expand(INSET);
        let width = (whole.width() * 0.21).clamp(225.0, 322.0);
        let (side, main) = whole.split_left_right_at_x(whole.left() + width);
        ui.painter()
            .vline(side.right(), side.y_range(), Stroke::new(1.0, p.line));
        let inside = side.shrink2(egui::vec2(8.0, 8.0));
        ui.scope_builder(UiBuilder::new().max_rect(inside).id_salt("sidebar"), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(side));
            sidebar::show(ui, self, cx);
        });
        let inside = main.shrink2(egui::vec2(PADDING, 12.0));
        ui.scope_builder(UiBuilder::new().max_rect(inside).id_salt("form"), |ui| {
            self.form(ui, cx);
        });
        self.dialogs(ui, cx);
    }
}

impl Editor {
    fn form(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        if self.draft.is_none() {
            ui.add_space(ui.available_height() / 2.0 - 30.0);
            ui.vertical_centered(|ui| {
                widgets::title(ui, tr("No profile selected"));
                note(
                    ui,
                    tr("Pick a profile from the list, or create one with the plus button."),
                );
            });
            return;
        }
        toolbar::show(ui, self, cx);
        ui.separator();
        let Some(draft) = &mut self.draft else { return };
        let faults = profile::validate_profile(draft.clone());
        toolbar::validation(ui, &mut self.faults_open, &faults);
        egui::ScrollArea::vertical()
            .id_salt((&self.selected, self.tab))
            .auto_shrink(false)
            .show(ui, |ui| {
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
        if own || self.changes_active(cx, &then) && cx.draft.dirty() {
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
            _ => false,
        }
    }

    fn run(&mut self, cx: &mut Cx<'_>, then: Then) {
        let bridge = &cx.link.bridge;
        match then {
            Then::New => {
                self.show_profile(None, empty_profile());
                self.dirty = true;
            }
            Then::Select(name) => match profile::load_profile(name.clone(), bridge) {
                Ok(loaded) => self.show_profile(Some(name), loaded),
                Err(e) => cx.nav.complain(i18n::error(&e)),
            },
            Then::Duplicate(new) => {
                let Some(source) = self.selected.clone() else {
                    return;
                };
                match profile::duplicate_profile(source, new.clone(), bridge) {
                    Ok(copy) => {
                        let tab = self.tab;
                        self.show_profile(Some(new.clone()), copy);
                        self.tab = tab;
                        cx.link.reload_profiles();
                        say(cx, r#"Duplicated as "{name}""#, &new);
                    }
                    Err(e) => cx.nav.complain(i18n::error(&e)),
                }
            }
            Then::Activate => {
                let Some(draft) = &self.draft else { return };
                cx.link.choose_vehicle(draft.name.clone());
                say(cx, r#"Activated "{name}""#, &draft.name);
            }
            Then::Save => self.store(cx, None),
            Then::Delete => {
                let Some(name) = self.selected.clone() else {
                    return;
                };
                let active = cx.v.profile.as_ref().is_some_and(|a| a.name == name);
                match profile::delete_profile(name.clone(), bridge) {
                    Ok(()) => {
                        (self.selected, self.draft, self.dirty) = (None, None, false);
                        if active {
                            // Reads the active vehicle again, together with the list.
                            cx.link.set_language(cx.prefs.language());
                        } else {
                            cx.link.reload_profiles();
                        }
                        say(cx, r#"Deleted "{name}""#, &name);
                    }
                    Err(e) => cx.nav.complain(i18n::error(&e)),
                }
            }
        }
    }

    fn show_profile(&mut self, selected: Option<String>, profile: ControllerProfile) {
        (self.selected, self.draft, self.dirty) = (selected, Some(profile), false);
        (self.tab, self.open) = (Tab::General, None);
    }

    /// Saves the draft, or a copy of it under `new`. A saved active vehicle is activated again.
    fn store(&mut self, cx: &mut Cx<'_>, new: Option<String>) {
        let Some(mut data) = self.draft.clone() else {
            return;
        };
        let original = match &new {
            Some(name) => {
                data.name = name.clone();
                None
            }
            None => self.selected.clone(),
        };
        if let Err(e) = profile::save_profile(data.clone(), original.clone(), &cx.link.bridge) {
            return cx.nav.complain(i18n::error(&e));
        }
        let name = data.name.clone();
        let active = cx.v.profile.as_ref().map(|a| &a.name);
        if original.is_some() && active == original.as_ref() {
            cx.link.choose_vehicle(name.clone());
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
        match profile::load_profile(name, &cx.link.bridge) {
            Ok(loaded) => (self.draft, self.dirty, self.open) = (Some(loaded), false, None),
            Err(e) => cx.nav.complain(i18n::error(&e)),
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
        match profile::import_profile(path, &cx.link.bridge) {
            Ok(imported) => {
                cx.link.reload_profiles();
                say(cx, r#"Imported "{name}""#, &imported.name);
                self.request(cx, Then::Select(imported.name));
            }
            Err(e) => cx.nav.complain(i18n::error(&e)),
        }
    }

    fn export(&mut self, cx: &mut Cx<'_>) {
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
        match profile::export_profile(name.clone(), path, &cx.link.bridge) {
            Ok(()) => say(cx, r#"Exported "{name}""#, &name),
            Err(e) => cx.nav.complain(i18n::error(&e)),
        }
    }

    fn name_dialog(&mut self, name: Name) {
        self.dialog = Some(Dialog::Name(name, String::new()));
    }

    fn ask_delete(&mut self) {
        self.dialog = Some(Dialog::Delete);
    }

    fn dialogs(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        match self.dialog.take() {
            None => {}
            Some(Dialog::Discard(then)) => {
                let text = tr("You have unsaved changes. Discard them?");
                match widgets::ask(ui.ctx(), tr("Unsaved changes"), text, tr("Discard")) {
                    None => self.dialog = Some(Dialog::Discard(then)),
                    Some(false) => {}
                    Some(true) => {
                        if self.changes_active(cx, &then) {
                            cx.draft.discard();
                        }
                        self.run(cx, then);
                    }
                }
            }
            Some(Dialog::Delete) => {
                let name = self.selected.clone().unwrap_or_default();
                let title = i18n::format(r#"Delete "{name}"?"#, &[("name", &name)]);
                let text = tr("This cannot be undone.");
                match widgets::ask(ui.ctx(), &title, text, tr("Delete")) {
                    None => self.dialog = Some(Dialog::Delete),
                    Some(false) => {}
                    Some(true) => self.request(cx, Then::Delete),
                }
            }
            Some(Dialog::Name(kind, typed)) => self.ask_name(ui, cx, kind, typed),
        }
    }

    fn ask_name(&mut self, ui: &mut Ui, cx: &mut Cx<'_>, kind: Name, mut typed: String) {
        let (title, yes) = match kind {
            Name::SaveAs => (tr("Save As"), tr("Save")),
            Name::Duplicate => (tr("Duplicate Profile"), tr("Duplicate")),
        };
        let shown = egui::Modal::new(egui::Id::unique("profile-name")).show(ui.ctx(), |ui| {
            ui.set_width(360.0);
            widgets::title(ui, title);
            ui.add_space(8.0);
            let hint = tr("New profile name");
            let field = fields::text(ui, &mut typed, hint, None);
            field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, hint));
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if !field.lost_focus() && ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            ui.add_space(10.0);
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
                Name::SaveAs => self.store(cx, Some(name)),
                Name::Duplicate => self.request(cx, Then::Duplicate(name)),
            }
        } else if !refused && !shown.should_close() {
            self.dialog = Some(Dialog::Name(kind, typed));
        }
    }
}

fn say(cx: &mut Cx<'_>, pattern: &str, name: &str) {
    cx.nav.say(i18n::format(pattern, &[("name", name)]));
}

#[cfg(test)]
#[path = "editor_tests.rs"]
pub(crate) mod tests;
