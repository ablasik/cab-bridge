use std::time::{Duration, Instant};

use cab_bridge::commands::serial::has_calibration;
use cab_bridge::models::AxisCalibration;
use cab_bridge_scene::Side;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use crate::page::Page;
use crate::testing::{Language, Window, picture, window};

fn lever(language: Language, lever: usize, calibrating: bool) -> Window {
    let mut window = window(language, Page::Desk);
    let nav = &mut window.state_mut().nav;
    if calibrating {
        nav.calibrate(lever);
    } else {
        nav.open_lever(lever);
    }
    window.run();
    window
}

fn click(window: &mut Window, label: &str) {
    window.get_by_label(label).click();
    window.run();
}

fn noticed(window: &Window) -> String {
    let notice = window.state().notices.last();
    notice.map_or(String::new(), |n| n.notice.text.clone())
}

/// The desk with a working drive lever, heard just now.
fn answer(window: &mut Window) {
    window.state().link.change(|v| {
        v.live = serde_json::from_str(r#"{"revision":7,"lampSupply":true,"playing":false,"levers":[{"raw":12288,"status":1,"motor":3},{"raw":0,"status":1,"motor":3}]}"#).ok();
        v.hear_a_frame();
    });
    window.run();
}

/// Waits for the thread of the desk, which answers with an error here: no port is open.
fn wait_for(window: &mut Window, notice: &str) {
    let since = Instant::now();
    loop {
        window.run();
        if noticed(window).contains(notice) {
            return;
        }
        assert!(since.elapsed() < Duration::from_secs(5), "no {notice}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_function_swaps_the_levers() {
    let mut window = lever(Language::English, 0, false);
    picture(&mut window, "levers-light-en");
    window
        .get_by_role_and_label(Role::ComboBox, "Function in the game")
        .click();
    window.run();
    window
        .get_all_by_label("Train Brake")
        .last()
        .expect("an option")
        .click();
    window.run();
    let app = window.state();
    let v = app.link.view();
    let axes = &app.draft.profile(&v).unwrap().axes;
    assert!(app.draft.dirty());
    assert_eq!((axes[0].index, axes[1].index), (1, 0));
}

#[test]
fn the_positions_are_stored_one_by_one() {
    let mut window = lever(Language::English, 1, false);
    picture(&mut window, "levers-steps");
    click(&mut window, "Store the positions");
    for (n, raw) in [100, 3000, 6000, 5000, 12000, 15000]
        .into_iter()
        .enumerate()
    {
        window.state().link.change(|v| v.raw_axes = vec![0, raw]);
        window.run();
        if n == 0 {
            picture(&mut window, "levers-capture");
        }
        if n == 1 {
            // A silent desk has no position to store.
            window.state().link.change(|v| v.heard = None);
            window.run();
            assert!(window.get_by_label("Store").accesskit_node().is_disabled());
            window.state().link.change(crate::live::View::hear_a_frame);
            window.run();
        }
        click(&mut window, "Store");
    }
    assert!(noticed(&window).starts_with("The positions did not follow each other"));
    window.get_by_label("Move the lever to: Fast charge");
    click(&mut window, "Cancel");
    window.get_by_label("Store the positions");
}

#[test]
fn stored_positions_are_deleted_only_after_a_question() {
    let mut window = lever(Language::English, 1, false);
    let bridge = window.state().link.bridge().clone();
    let stored = || has_calibration(1, &bridge);
    let folder = std::env::temp_dir().join(format!("cabbridge-stops-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let even = |window: &Window| {
        let role = Role::Button;
        let button = window.get_by_role_and_label(role, "Even spacing");
        !button.accesskit_node().is_disabled()
    };
    assert!(!even(&window), "nothing is stored");
    {
        let mut s = bridge.lock();
        s.settings_dir = folder.clone();
        s.active_profile = window.state().link.view().profile;
        let name = s.active_profile.as_ref().unwrap().name.clone();
        let stops = AxisCalibration {
            step_thresholds: vec![1, 2, 3],
            hysteresis: 1,
        };
        s.user_settings.set_calibration(&name, 1, stops);
    }
    window.run();
    click(&mut window, "Even spacing");
    window.get_by_label("This deletes the stored positions of this lever.");
    click(&mut window, "Cancel");
    assert!(stored());
    click(&mut window, "Even spacing");
    click(&mut window, "Delete");
    assert!(!stored() && !even(&window));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_calibration_stores_through_the_desk() {
    let mut window = lever(Language::English, 0, true);
    window.get_by_label("Neutral zone");
    window.get_by_role_and_label(Role::CheckBox, "Emergency brake at the end");
    answer(&mut window);
    picture(&mut window, "levers-calibration");
    click(&mut window, "Store full braking, stored");
    wait_for(&mut window, "Controller not connected");
}

#[test]
fn the_haptics_tab_drafts_a_preset_and_opens_the_curve() {
    let mut window = lever(Language::English, 0, false);
    click(&mut window, "Haptics");
    answer(&mut window);
    window.get_by_label("In sync with desk");
    picture(&mut window, "levers-haptics");
    window
        .get_by_role_and_label(Role::ComboBox, "Force profile")
        .click();
    window.run();
    click(&mut window, "S5 Traxx, drive");
    window.get_by_label("Discard changes");
    // A look at another tab, lever or page does not cost the draft.
    click(&mut window, "Calibration");
    for page in [Page::Buttons, Page::Levers] {
        window.state_mut().nav.go(page);
        window.run();
    }
    window.state_mut().nav.open_lever(1);
    window.run();
    window.state_mut().nav.open_lever(0);
    window.run();
    click(&mut window, "Haptics");
    window.get_by_label("Discard changes");
    window
        .state()
        .link
        .change(|v| v.config.as_mut().unwrap().revision = Some(8));
    window.run();
    answer(&mut window);
    click(&mut window, "Keep my draft");
    click(&mut window, "Haptics editor");
    let app = window.state();
    assert_eq!(app.nav.page, Page::Haptics);
    assert_eq!((app.nav.curve.side, app.nav.curve.feel), (Side::Drive, 5));
}

/// A newer firmware may have more of them.
#[test]
fn an_unknown_force_profile_is_no_change() {
    let mut window = lever(Language::English, 0, false);
    window.state().link.change(|v| {
        v.config.as_mut().unwrap().levers[0].feel = Some(200);
    });
    click(&mut window, "Haptics");
    answer(&mut window);
    assert!(window.query_by_label("Discard changes").is_none());
    let profile = window.get_by_role_and_label(Role::ComboBox, "Force profile");
    assert_eq!(profile.value().as_deref(), Some("Unknown force profile"));
    profile.click();
    window.run();
    window.get_by_label_contains("does not know");
    let movable = |window: &Window| {
        let slider = window.get_by_role_and_label(Role::Slider, "Force scale");
        !slider.accesskit_node().is_disabled()
    };
    assert!(!movable(&window));
    click(&mut window, "S5 Traxx, drive");
    window.get_by_label("Discard changes");
    assert!(movable(&window));
    click(&mut window, "Haptics editor");
    let curve = &window.state().nav.curve;
    assert_eq!(curve.feel, 5);
}

#[test]
fn a_silent_desk_shows_no_old_position() {
    for (desk, axes) in [
        (false, vec![16383, 0, -1]),
        (true, vec![16383, 0, -1, -1, -1, -1, -1, -1, 0]),
    ] {
        let mut window = lever(Language::English, 0, false);
        let shown = |window: &Window| {
            let v = window.state().link.view();
            assert_eq!(crate::twin::is_desk(&v), desk);
            let pose = crate::twin::pose(&v);
            let text = window.query_all_by_label_contains("100 %").count() > 0;
            (text, pose.levers[0] < -1.0, !pose.pressed.is_empty())
        };
        window.state().link.change(|v| {
            v.live = None;
            v.controller.axes = axes;
            v.controller.buttons = 1 << 8;
            v.hear_a_frame();
        });
        window.run();
        assert_eq!(shown(&window), (true, true, true), "{desk}");
        window.state().link.change(|v| v.heard = None);
        window.run();
        assert_eq!(shown(&window), (false, false, false), "{desk}");
    }
}

#[test]
fn a_foreign_controller_shows_a_list_of_its_parts() {
    let mut window = lever(Language::Polish, 0, false);
    window
        .state()
        .link
        .change(|v| v.controller.axes = vec![12000, 0, -1]);
    window.run();
    assert!(window.query_by_label("Haptyka").is_none());
    assert!(window.query_by_label("Kamera").is_none());
    // In the list and in the dock below it.
    assert_eq!(window.get_all_by_label("Train Brake").count(), 2);
    picture(&mut window, "levers-foreign");
}

#[test]
fn polish_in_both_themes_and_in_a_small_window() {
    let mut window = lever(Language::Polish, 0, false);
    picture(&mut window, "levers-pl-light");
    window.get_by_label("Ciemny").click();
    window.run();
    picture(&mut window, "levers-pl-dark");
    for (tab, name) in [("Haptyka", "haptics"), ("Kalibracja", "calibration")] {
        click(&mut window, tab);
        window.set_size(egui::vec2(1024.0, 600.0));
        window.run();
        answer(&mut window);
        picture(&mut window, &format!("levers-pl-{name}-small"));
    }
}

#[test]
fn another_type_asks_before_the_stored_range_is_lost() {
    let mut window = lever(Language::English, 0, true);
    answer(&mut window);
    let choose = |window: &mut Window| {
        window.get_by_role_and_label(Role::ComboBox, "Type").click();
        window.run();
        window
            .get_all_by_label("Train brake or other, two ends")
            .last()
            .unwrap()
            .click();
        window.run();
        window.get_by_label("This deletes the stored range of this lever.");
    };
    choose(&mut window);
    click(&mut window, "Cancel");
    assert!(window.query_by_label("Change the type").is_none());
    assert_eq!(noticed(&window), "", "nothing was sent");
    choose(&mut window);
    click(&mut window, "Change the type");
    wait_for(&mut window, "Controller not connected");
}
