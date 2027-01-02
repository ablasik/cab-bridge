//! The editor in a window that may write into a folder of its own.

use std::path::PathBuf;
use std::time::Duration;

use egui_kittest::kittest::Queryable as _;

use super::*;
use crate::page::Page;
use crate::testing::{Language, Window, picture, window};

/// A window that may write: into a folder of its own, and without a game.
pub(crate) struct Own {
    pub window: Window,
    pub folder: PathBuf,
}

impl Drop for Own {
    fn drop(&mut self) {
        // A folder left in the temporary ones harms nothing.
        drop(std::fs::remove_dir_all(&self.folder));
    }
}

impl Own {
    pub fn new(language: Language, name: &str) -> Self {
        let window = window(language, Page::Desk);
        let folder =
            std::env::temp_dir().join(format!("cabbridge-editor-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        {
            let mut s = window.state().link.bridge().lock();
            s.profile_dirs.user = folder.join("profiles");
            s.settings_dir = folder.clone();
            s.bridge_mode = cab_bridge::settings::BridgeMode::Disabled;
        }
        Self { window, folder }
    }

    /// Steps until the threads of the bridge answered.
    pub fn until(&mut self, done: impl Fn(&Window) -> bool) {
        for _ in 0..300 {
            self.window.run_steps(8);
            if done(&self.window) {
                // What arrived during the last frame shows in the next ones.
                self.window.run_steps(8);
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no answer");
    }

    pub fn click(&mut self, label: &str) {
        assert!(self.window.query_by_label(label).is_some(), "no {label}");
        self.window.get_by_label(label).click();
        self.window.run_steps(8);
    }

    fn type_into(&mut self, label: &str, text: &str) {
        let role = egui::accesskit::Role::TextInput;
        self.window.get_by_role_and_label(role, label).focus();
        self.window.run_steps(8);
        self.window
            .get_by_role_and_label(role, label)
            .type_text(text);
        self.window.run_steps(8);
    }

    fn edit(&mut self, name: &str) {
        self.window.state_mut().nav.open_editor(Some(name.into()));
        self.until(|w| !w.state().link.view().profiles.is_empty());
    }

    fn editor(&self) -> &Editor {
        &self.window.state().pages.editor
    }

    fn draft(&self) -> &ControllerProfile {
        self.editor().draft.as_ref().unwrap()
    }

    fn saved(&self, name: &str) -> ControllerProfile {
        let bridge = &self.window.state().link.bridge();
        profile::load_profile(name, bridge).unwrap()
    }

    fn ctrl(&mut self, key: Key) {
        self.window.key_press_modifiers(Modifiers::COMMAND, key);
        self.window.run_steps(8);
    }
}

#[test]
fn an_edit_is_saved_beside_the_bundled_profile_and_the_original_comes_back() {
    let mut own = Own::new(Language::English, "save");
    let key = crate::haptics_curve::binding("eu07-desk", cab_bridge_scene::Side::Brake);
    let links = &mut own.window.state_mut().prefs.values.curve_links;
    links.insert(key.clone(), "Soft".into());
    own.edit("eu07-desk");
    assert!(!own.editor().dirty);
    own.type_into("Description", "!");
    assert!(own.editor().dirty);
    own.ctrl(Key::S);
    assert!(!own.editor().dirty);
    assert!(own.saved("eu07-desk").description.contains('!'));
    own.until(|w| w.state().link.view().profiles.iter().any(|p| p.changed));

    picture(&mut own.window, "editor-changed");
    assert!(own.window.query_by_label("Delete").is_none());
    own.click("Restore original");
    own.window
        .get_by_label("Your changes to this vehicle are deleted. This cannot be undone.");
    // The button of the question is the last one with this name.
    own.window
        .get_all_by_label("Restore original")
        .last()
        .unwrap()
        .click();
    own.window.run_steps(8);
    assert!(!own.draft().description.contains('!') && !own.editor().dirty);
    assert!(!own.saved("eu07-desk").description.contains('!'));
    own.until(|w| w.state().link.view().profiles.iter().all(|p| !p.changed));
    own.window.get_by_label("Delete");
    // They belong to the name, which the original has again.
    assert!(
        own.window
            .state()
            .prefs
            .values
            .curve_links
            .contains_key(&key)
    );
}

#[test]
fn a_new_profile_is_refused_until_it_is_complete_and_leaving_it_asks() {
    let mut own = Own::new(Language::English, "new");
    let old = crate::haptics_curve::binding("Mine", cab_bridge_scene::Side::Drive);
    let links = &mut own.window.state_mut().prefs.values.curve_links;
    links.insert(old, "Hard".into());
    own.edit("eu07-desk");
    own.ctrl(Key::N);
    assert!(own.editor().selected.is_none() && own.editor().dirty);
    own.type_into("Name", "Mine");
    own.ctrl(Key::S);
    assert!(own.editor().dirty, "saved without a locomotive");

    own.window.state_mut().nav.go(Page::Vehicles);
    own.window.run_steps(8);
    own.window.get_by_label("Save them before you go on?");
    own.click("Cancel");
    assert_eq!(own.window.state().nav.page, Page::Editor);

    own.type_into("Locomotive", "EU07");
    own.click("Levers");
    own.click("Add lever");
    own.click("Unnamed");
    own.type_into("Name", "Drive");
    own.ctrl(Key::S);
    assert!(!own.editor().dirty);
    assert_eq!(own.saved("Mine").axes[0].name, "Drive");

    // A rename leaves one file, and the curves of the levers stay with the vehicle.
    let key = |vehicle| crate::haptics_curve::binding(vehicle, cab_bridge_scene::Side::Brake);
    let links = &mut own.window.state_mut().prefs.values.curve_links;
    assert!(
        links.is_empty(),
        "left behind by an earlier vehicle of this name"
    );
    links.insert(key("Mine"), "Soft".into());
    own.click("General");
    own.type_into("Name", "2");
    own.click("Save");
    assert_eq!(own.editor().selected.as_deref(), Some("Mine2"));
    let files = std::fs::read_dir(own.folder.join("profiles")).unwrap();
    assert_eq!(files.count(), 1);
    let links = &own.window.state().prefs.values.curve_links;
    assert_eq!(links.get(&key("Mine2")).map(String::as_str), Some("Soft"));
    assert_eq!(links.len(), 1);
}

#[test]
fn a_bundled_vehicle_keeps_its_curves_beside_the_renamed_one() {
    let mut own = Own::new(Language::English, "curves");
    let key = |vehicle| crate::haptics_curve::binding(vehicle, cab_bridge_scene::Side::Brake);
    let links = &mut own.window.state_mut().prefs.values.curve_links;
    links.insert(key("eu07-desk"), "Soft".into());
    own.edit("eu07-desk");
    own.type_into("Name", "2");
    own.ctrl(Key::S);
    let links = &own.window.state().prefs.values.curve_links;
    for name in ["eu07-desk", "eu07-desk2"] {
        assert_eq!(links.get(&key(name)).map(String::as_str), Some("Soft"));
    }
}

#[test]
fn copies_and_imports_get_their_own_names_and_undo_leads_back_to_the_file() {
    let mut own = Own::new(Language::English, "copy");
    let key = |vehicle| crate::haptics_curve::binding(vehicle, cab_bridge_scene::Side::Brake);
    let links = &mut own.window.state_mut().prefs.values.curve_links;
    links.insert(key("eu07-desk"), "Soft".into());
    own.edit("eu07-desk");
    own.type_into("Description", "!");
    own.click("Undo");
    assert!(!own.editor().dirty && !own.draft().description.contains('!'));

    own.click("Duplicate");
    own.type_into("Name of the new vehicle", "Copy");
    own.window
        .get_all_by_label("Duplicate")
        .last()
        .unwrap()
        .click();
    own.window.run_steps(8);
    assert_eq!(own.editor().selected.as_deref(), Some("Copy"));

    own.click("Save As");
    own.type_into("Name of the new vehicle", "Third");
    own.window.key_press(Key::Enter);
    own.window.run_steps(8);
    assert_eq!(own.editor().selected.as_deref(), Some("Third"));
    assert_eq!(own.saved("Copy").axes.len(), own.saved("Third").axes.len());
    let curve = |own: &Own, name| {
        let links = &own.window.state().prefs.values.curve_links;
        links.get(&key(name)).cloned()
    };
    for name in ["eu07-desk", "Copy", "Third"] {
        assert_eq!(curve(&own, name).as_deref(), Some("Soft"), "{name}");
    }
    // A later vehicle with this name begins without them.
    own.until(|w| {
        let all = w.state().link.view().profiles;
        all.iter().any(|p| p.own && p.name == "Third")
    });
    own.click("Delete");
    own.window
        .get_all_by_label("Delete")
        .last()
        .unwrap()
        .click();
    own.window.run_steps(8);
    assert_eq!(own.editor().selected, None);
    assert_eq!(curve(&own, "Third"), None);
    assert!(curve(&own, "Copy").is_some());
    own.edit("Copy");

    let file = own.folder.join("in.json");
    std::fs::write(&file, serde_json::to_vec(own.draft()).unwrap()).unwrap();
    let app = own.window.state_mut();
    // Left behind by an older version.
    let links = &mut app.prefs.values.curve_links;
    links.insert(key("Copy-2"), "Soft".into());
    let v = app.link.view();
    let mut cx = Cx {
        v: &v,
        link: &app.link,
        nav: &mut app.nav,
        draft: &mut app.draft,
        prefs: &mut app.prefs,
        desk: &mut app.desk,
        log: &app.log,
        gpu: None,
    };
    app.pages.editor.import_from(&mut cx, &file);
    assert_eq!(own.editor().selected.as_deref(), Some("Copy-2"));
    assert_eq!(curve(&own, "Copy-2"), None);
}

#[test]
fn the_active_vehicle_follows_its_saved_profile_and_shared_changes_are_asked_about() {
    let mut own = Own::new(Language::English, "active");
    own.edit("impuls2-desk");
    let app = own.window.state_mut();
    let v = app.link.view();
    app.draft.change(&v, |p| p.locomotive = "Shared".into());
    own.type_into("Description", "!");
    // The bar of the desk pages has a button of the same name.
    own.ctrl(Key::S);
    assert!(own.editor().dirty, "saved without the question");
    own.click("Discard");
    assert!(!own.editor().dirty && !own.window.state().draft.dirty());
    own.until(|w| {
        let active = w.state().link.view().profile;
        active.is_some_and(|p| p.description.contains('!'))
    });
}

#[test]
fn leaving_can_save_and_a_refused_save_stays() {
    let mut own = Own::new(Language::English, "leave");
    let leave = |own: &mut Own| {
        own.window.state_mut().nav.go(Page::Vehicles);
        own.window.run();
        // The toolbar has one too, below the question.
        let save = own.window.get_all_by_label("Save").last().unwrap();
        save.click();
        own.window.run();
    };
    own.edit("eu07-desk");
    own.ctrl(Key::N);
    leave(&mut own);
    assert_eq!(own.window.state().nav.page, Page::Editor);
    assert!(own.editor().dirty, "a profile without a name was given up");

    own.edit("eu07-desk");
    own.type_into("Description", "!");
    leave(&mut own);
    assert_eq!(own.window.state().nav.page, Page::Vehicles);
    let bridge = own.window.state().link.bridge();
    let saved = cab_bridge::commands::profile::load_profile("eu07-desk", bridge).unwrap();
    assert!(saved.description.contains('!'));
}

/// A horn in place of the emergency brake must not go on as one.
#[test]
fn another_topic_drops_the_role_of_the_old_one() {
    let mut own = Own::new(Language::English, "role");
    own.edit("impuls2-desk");
    let stop = own.draft().buttons.iter().position(|b| b.index == 9);
    for (tab, open) in [(Tab::Axes, Some(0)), (Tab::Buttons, stop)] {
        let editor = &mut own.window.state_mut().pages.editor;
        (editor.tab, editor.open) = (tab, open);
        own.window.run();
        own.type_into("MQTT Topic", "x");
    }
    let draft = own.draft();
    assert!(draft.axes[0].mqtt_topic.contains('x') && draft.axes[0].role.is_none());
    assert_eq!(draft.buttons[stop.unwrap()].extra.role, None);
}

/// The files of a game that the program does not know.
#[test]
fn a_second_game_can_be_chosen_and_brings_its_own_vehicles() {
    let mut own = Own::new(Language::English, "game");
    own.window.state_mut().nav.go(Page::Settings);
    own.window.run();
    // With one game there is nothing to choose.
    own.window.state().link.change(|v| v.games.truncate(1));
    own.window.run();
    assert!(own.window.query_by_label("Game: SimRail").is_none());

    let games = own.folder.join("profiles/games");
    std::fs::create_dir_all(&games).unwrap();
    let game = r#"{"id": "other", "name": "Other", "port": 1884}"#;
    std::fs::write(games.join("other.json"), game).unwrap();
    let vehicle = include_str!("../../../profiles/impuls2-desk.json");
    let mut vehicle: ControllerProfile = serde_json::from_str(vehicle).unwrap();
    (vehicle.name, vehicle.game) = ("mine".into(), "other".into());
    let json = serde_json::to_string(&vehicle).unwrap();
    std::fs::write(own.folder.join("profiles/mine.json"), json).unwrap();
    let all = cab_bridge::commands::game::list_games(own.window.state().link.bridge());
    own.window.state().link.change(|v| v.games = all);
    own.window.run();

    picture(&mut own.window, "settings-game");
    own.click("Game: SimRail");
    own.click("Other");
    own.until(|w| {
        w.state()
            .link
            .view()
            .profile
            .is_some_and(|p| p.name == "mine")
    });
    let v = own.window.state().link.view();
    assert_eq!((v.chosen_game.port, v.profiles.len()), (1884, 1));
    let settings = own
        .window
        .state()
        .link
        .bridge()
        .lock()
        .user_settings
        .clone();
    // What an older version of the app reads stays as it was.
    assert_eq!(settings.last_profile, None);
    assert_eq!(settings.last_vehicle("other").unwrap(), "mine");
}

/// A gauge with a zone, so that its fields are in the picture.
fn with_a_gauge(d: &mut cab_bridge::models::ControllerProfile) {
    if d.gauges.is_empty() {
        d.gauges.push(cab_bridge::models::DashboardGauge {
            name: "Speed".into(),
            mqtt_topic: "physics_output_eu07/hasler_speed".into(),
            unit: "km/h".into(),
            min: 0.0,
            max: 160.0,
            decimals: 0,
            zones: vec![cab_bridge::models::GaugeZone {
                hi: 160.0,
                severity: cab_bridge::models::Severity::Warning,
            }],
        });
    }
}

#[test]
fn pictures_of_the_editor() {
    for language in Language::ALL {
        let mut own = Own::new(language, language.id());
        own.edit("impuls2-desk");
        for dark in [false, true] {
            let theme = if dark {
                crate::prefs::Theme::Dark
            } else {
                crate::prefs::Theme::Light
            };
            own.window.state_mut().prefs.values.theme = theme;
            for size in [[1600.0, 1000.0], [1024.0, 600.0]] {
                own.window.set_size(size.into());
                for tab in [
                    Tab::General,
                    Tab::Axes,
                    Tab::Buttons,
                    Tab::Leds,
                    Tab::Gauges,
                    Tab::Screen,
                ] {
                    let editor = &mut own.window.state_mut().pages.editor;
                    (editor.tab, editor.open) = (tab, Some(0));
                    if tab == Tab::Gauges {
                        with_a_gauge(editor.draft.as_mut().unwrap());
                    }
                    own.window.run_steps(8);
                    let name = format!(
                        "editor-{language}-{}-{}-{tab:?}",
                        if dark { "dark" } else { "light" },
                        size[0]
                    );
                    picture(&mut own.window, &name);
                    assert!(
                        !own.editor().dirty,
                        "{tab:?} changed the profile by showing it"
                    );
                    if tab == Tab::Gauges {
                        own.window.state_mut().pages.editor.dirty = false;
                    }
                }
            }
        }
    }
}

#[test]
fn a_vehicle_that_comes_with_the_app_has_nothing_to_delete() {
    let mut own = Own::new(Language::English, "bundled");
    own.edit("impuls2-desk");
    own.click("Delete");
    assert!(own.editor().dialog.is_none());
    own.click("Duplicate");
    own.type_into("Name of the new vehicle", "Mine");
    own.window.key_press(Key::Enter);
    own.until(|w| {
        let v = w.state().link.view();
        v.profiles.iter().any(|p| p.name == "Mine")
    });
    own.click("Delete");
    assert!(own.editor().dialog.is_some());
    // The question is answered first.
    own.ctrl(Key::Num1);
    assert_eq!(own.window.state().nav.page, Page::Editor);
}

#[test]
fn changes_go_back_and_forth_and_a_copy_needs_a_free_name() {
    let mut own = Own::new(Language::English, "steps");
    own.edit("eu07-desk");
    let axes = own.draft().axes.len();
    own.click("Levers");
    own.click("Add lever");
    // Without a text field the keys are for the vehicle.
    own.ctrl(Key::Z);
    assert_eq!(own.draft().axes.len(), axes);
    assert!(!own.editor().dirty, "as the file has it");
    own.ctrl(Key::Y);
    assert_eq!(own.draft().axes.len(), axes + 1);
    assert!(own.editor().dirty);
    own.ctrl(Key::Z);

    own.click("Duplicate");
    own.type_into("Name of the new vehicle", "EU07-Desk");
    own.window
        .get_by_label("There is a vehicle with this name already.");
    own.window.key_press(Key::Enter);
    own.window.run_steps(8);
    assert_eq!(own.editor().selected.as_deref(), Some("eu07-desk"));
}

#[test]
fn many_steps_still_lead_back_to_the_file() {
    let profile = include_str!("../../../profiles/impuls2-desk.json");
    let profile: ControllerProfile = serde_json::from_str(profile).unwrap();
    let mut steps = super::Steps::default();
    for n in 0..200u8 {
        let mut before = profile.clone();
        before.name = n.to_string();
        steps.changed(before, f64::from(n) * 10.0);
    }
    assert_eq!(steps.undo.len(), super::STEPS);
    assert_eq!(steps.undo[0].name, "0");
    assert_eq!(steps.undo.last().unwrap().name, "199");
}

#[test]
fn a_fault_leads_to_its_tab() {
    let mut own = Own::new(Language::English, "faults");
    own.edit("eu07-desk");
    own.click("Levers");
    own.click("Add lever");
    own.click("General");
    own.ctrl(Key::S);
    assert!(own.editor().dirty && own.editor().faults_open);
    let unnamed = own.draft().axes.iter().find(|a| a.name.is_empty());
    let number = unnamed.map(|a| a.index);
    let fault = format!("Lever {} needs a name", number.unwrap());
    own.window
        .get_by_role_and_label(egui::Role::Link, &fault)
        .click();
    own.window.run_steps(8);
    assert_eq!(own.editor().tab, super::Tab::Axes);
}
