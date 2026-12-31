use std::time::{Duration, UNIX_EPOCH};

use egui_kittest::kittest::Queryable as _;

use super::tests_panel::{Travel, can_test};
use super::*;
use crate::controller::Live;
use crate::page::Page;
use crate::testing::{Language, Window, picture, window};

fn said(live: &str) -> Live {
    serde_json::from_str(live).unwrap()
}

#[test]
fn the_lamps_are_tested_only_on_a_resting_desk() {
    let ok = r#"{"lampSupply":true,"playing":false,"levers":[]}"#;
    assert!(can_test(Some(&said(ok))));
    assert!(!can_test(None));
    for wrong in [
        r#"{"lampSupply":true,"levers":[]}"#,
        r#"{"lampSupply":true,"playing":true,"levers":[]}"#,
        r#"{"lampSupply":true,"playing":false,"sweeping":true,"levers":[]}"#,
        r#"{"lampSupply":false,"playing":false,"levers":[]}"#,
        r#"{"lampSupply":true,"playing":false,"weakFive":true,"levers":[]}"#,
        r#"{"lampSupply":true,"playing":false,"lampShort":true,"levers":[]}"#,
    ] {
        assert!(!can_test(Some(&said(wrong))), "{wrong}");
    }
}

#[test]
fn a_recording_keeps_the_travel_and_the_buttons_and_the_report_says_them() {
    let mut panel = Panel::default();
    panel.record([Some(0.5), None], &[3]);
    panel.record([Some(0.2), None], &[3, 4]);
    panel.record([Some(0.9), None], &[]);
    assert_eq!(
        panel.ranges,
        [
            Some(Travel {
                low: 0.2,
                high: 0.9
            }),
            None
        ]
    );
    assert_eq!(panel.buttons, [3, 4]);
    let live = said(r#"{"lampSupply":true,"portMv":20000,"levers":[]}"#);
    let report = panel.report(None, Some(&live), UNIX_EPOCH + Duration::from_secs(1));
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["date"], "1970-01-01T00:00:01.000Z");
    assert_eq!(report["sensors"]["portMv"], 20000);
    assert_eq!(report["test"]["ranges"][1], serde_json::json!([]));
    assert_eq!(report["test"]["buttons"], serde_json::json!([3, 4]));
}

fn steps(window: &mut Window) {
    window
        .state()
        .link
        .change(super::super::live::View::hear_a_frame);
    window.run_steps(3);
}

#[test]
fn a_recording_and_the_lamp_test_from_the_page() {
    let mut window = window(Language::English, Page::Service);
    steps(&mut window);
    window.get_by_label("Record travel and buttons").click();
    steps(&mut window);
    window
        .state()
        .link
        .change(|v| v.controller.buttons = 1 << 3);
    steps(&mut window);
    window.get_by_label("Stop recording").click();
    steps(&mut window);
    assert_eq!(
        window.get_all_by_label_contains("Travel recorded").count(),
        2
    );

    // The bridge of the test has no port, so the desk refuses and nothing is sent.
    window.get_by_label("Test lamps").click();
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(5));
        steps(&mut window);
        if window
            .query_by_label("Write rejected. Check the motor and the connection.")
            .is_some()
        {
            break;
        }
    }
    window.get_by_label("Write rejected. Check the motor and the connection.");
    assert!(!window.state().pages.service.panel.lamps_on);
}

#[test]
fn leaving_the_page_ends_the_lamp_test() {
    let mut window = window(Language::English, Page::Service);
    window.state_mut().pages.service.panel.lamps_on = true;
    window.state_mut().nav.go(Page::Desk);
    window.run_steps(2);
    assert!(!window.state().pages.service.panel.lamps_on);
    // The stop went to the bridge, which has no desk and says so.
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(5));
        window.run_steps(1);
        if !window.state().notices.is_empty() {
            break;
        }
    }
    assert!(
        window
            .state()
            .notices
            .last()
            .is_some_and(|n| n.notice.mood == cab_bridge_ui::Mood::Bad)
    );
}

#[test]
fn the_game_drives_and_the_lamps_stay_alone() {
    let mut window = window(Language::English, Page::Service);
    window.state().link.change(|v| {
        v.live.as_mut().unwrap().playing = Some(true);
    });
    steps(&mut window);
    window.get_by_label("Test lamps").click();
    steps(&mut window);
    assert!(!window.state().pages.service.panel.lamps_on);
    let why = "Connect the desk and close the game before testing.";
    assert_eq!(window.get_all_by_label(why).count(), 1);
}

#[test]
fn the_page_in_both_themes_and_in_a_small_window() {
    for (language, dark, size) in [
        (Language::Polish, false, [1600.0, 1000.0]),
        (Language::Polish, true, [1600.0, 1000.0]),
        (Language::English, false, [1600.0, 1000.0]),
        (Language::Polish, false, [1024.0, 600.0]),
    ] {
        let mut window = window(language, Page::Service);
        window.state_mut().prefs.values.theme = if dark {
            crate::prefs::Theme::Dark
        } else {
            crate::prefs::Theme::Light
        };
        window.set_size(egui::vec2(size[0], size[1]));
        for _ in 0..3 {
            steps(&mut window);
        }
        let theme = if dark { "dark" } else { "light" };
        picture(
            &mut window,
            &format!("service-{language}-{theme}-{}", size[0]),
        );
    }
}

fn log_lost_game() {
    tracing::warn!(
        cause = "Connection refused (os error 61)",
        "MQTT connection lost"
    );
}

/// A refused disconnect, a lost game and a good start.
fn log_events() {
    tracing::info!("Serial reader started");
    (0..4).for_each(|_| log_lost_game());
    tracing::error!(
        cause = "panicked at crates/app/src/main.rs:1:1",
        "Internal error"
    );
}

fn with_events(window: &mut Window) {
    let _guard = window.state().log.listen();
    log_events();
    let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    let app = window.state_mut();
    let _language = cab_bridge_ui::text::scope(app.prefs.language().id());
    app.nav
        .fail(&cab_bridge::error::BridgeError::Export(denied));
    window.run_steps(3);
}

#[test]
fn the_details_of_a_message_lead_to_its_event_and_the_list_is_filtered() {
    let mut window = window(Language::English, Page::Desk);
    with_events(&mut window);
    window.get_by_label("Export failed. Choose another folder or check the free space.");
    window.get_by_label("Details").click();
    window.run_steps(4);
    assert_eq!(window.state().nav.page, Page::Service);
    assert!(window.state().notices.is_empty());
    window.get_by_label("Cause");
    window.get_by_label("permission denied");
    window.get_by_label_contains("Warning: MQTT connection lost ×4");
    window.get_by_label("Problems").click();
    steps(&mut window);
    assert!(
        window
            .query_by_label_contains("Serial reader started")
            .is_none()
    );
    window.get_by_label("Only errors").click();
    steps(&mut window);
    assert!(
        window
            .query_by_label_contains("MQTT connection lost")
            .is_none()
    );
    window
        .get_by_label_contains("Error: Internal error")
        .click();
    steps(&mut window);
    window.get_by_label("panicked at crates/app/src/main.rs:1:1");
    steps(&mut window);
    window.get_by_label("Test lamps");
}

#[test]
fn a_message_without_an_event_has_no_details() {
    let mut window = window(Language::English, Page::Desk);
    window.state_mut().nav.complain("Choose a free angle");
    window.run_steps(3);
    window.get_by_label("Choose a free angle");
    assert!(window.query_by_label("Details").is_none());
}

#[test]
fn the_report_does_not_have_the_password_of_the_desk() {
    let window = window(Language::English, Page::Service);
    let app = window.state();
    app.link.bridge().lock().user_settings.desk_key = Some("abcdefghjkmn".into());
    let v = app.link.view();
    let parts = diagnostics::sections(&v, &app.link, None, &Panel::default());
    let all = parts.map(|s| s.text).join("\n");
    assert!(!all.contains("abcdefghjkmn"));
    for known in [
        "knows the password of the desk: true",
        "Pico 2 W",
        "3.3.0",
        "vehicle: ",
    ] {
        assert!(all.contains(known), "{known}: {all}");
    }
}

#[test]
fn the_diagnostics_in_both_themes_and_in_a_small_window() {
    for (language, theme, size) in [
        (
            Language::Polish,
            crate::prefs::Theme::Light,
            [1600.0, 1000.0],
        ),
        (
            Language::Polish,
            crate::prefs::Theme::Dark,
            [1600.0, 1000.0],
        ),
        (
            Language::Polish,
            crate::prefs::Theme::Light,
            [1024.0, 600.0],
        ),
    ] {
        let mut window = window(language, Page::Service);
        window.state_mut().prefs.values.theme = theme;
        window.set_size(egui::vec2(size[0], size[1]));
        with_events(&mut window);
        picture(&mut window, &format!("notice-{theme:?}-{}", size[0]));
        window.get_by_label("Szczegóły").click();
        for _ in 0..3 {
            steps(&mut window);
        }
        picture(&mut window, &format!("diagnostics-{theme:?}-{}", size[0]));
    }
}

#[test]
fn the_answer_of_a_test_that_was_left_is_not_shown() {
    let mut window = window(Language::English, Page::Service);
    steps(&mut window);
    window.get_by_label("Test lamps").click();
    window.run_steps(1);
    window.state_mut().nav.go(Page::Desk);
    window.run_steps(2);
    window.state_mut().nav.go(Page::Service);
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(5));
        steps(&mut window);
    }
    assert!(
        window
            .query_by_label("Write rejected. Check the motor and the connection.")
            .is_none()
    );
}

/// A click on the tab of the page that is open would end the recording.
#[test]
fn the_tab_of_the_open_page_changes_nothing() {
    let mut window = window(Language::English, Page::Service);
    steps(&mut window);
    window.get_by_label("Record travel and buttons").click();
    steps(&mut window);
    window.get_all_by_label("Service").next().unwrap().click();
    steps(&mut window);
    window.get_by_label("Stop recording");
}

/// Whoever drives has another page open, and comes here after the fault.
#[test]
fn the_last_minute_is_kept_from_another_page_and_after_the_desk_is_gone() {
    let mut window = window(Language::Polish, Page::Desk);
    window.run();
    window.state().link.change(|v| {
        v.port = None;
        (v.live, v.config) = (None, None);
    });
    window.state_mut().nav.go(Page::Service);
    window.run();
    window.get_by_label("Ostatnia minuta przed utratą pulpitu");
    window.get_by_label("20,00 – 20,00 V");
}

#[test]
fn a_tested_button_says_so() {
    let mut window = window(Language::Polish, Page::Service);
    window.state_mut().pages.service.panel.buttons = vec![6];
    window.run();
    window.get_by_label("Czuwak i SHP, wciśnięty");
    window.get_by_label("Tempomat");
    window.set_size(egui::vec2(1280.0, 720.0));
    window.run();
    picture(&mut window, "service-tested");
    window.set_size(egui::vec2(1920.0, 1080.0));
    window.state_mut().nav.go(Page::Settings);
    window.run();
    picture(&mut window, "settings-wide");
    let role = egui::Role::ComboBox;
    let language = window.get_by_role_and_label(role, "Język: Polski").rect();
    assert!(language.right() < 940.0, "{language:?}");
}

#[test]
fn the_tests_say_what_they_wait_for() {
    let live = |json: &str| serde_json::from_str::<Live>(json).unwrap();
    let reason = |json| super::tests_panel::held_back(Some(&live(json))).unwrap_or_default();
    assert!(super::tests_panel::held_back(None).is_some_and(|r| r.contains("connected desk")));
    assert!(reason(r#"{"playing":true,"lampSupply":true,"levers":[]}"#).contains("game"));
    let sweeping = r#"{"playing":false,"sweeping":true,"lampSupply":true,"levers":[]}"#;
    assert!(reason(sweeping).contains("found their zero"));
    assert!(reason(r#"{"playing":false,"lampSupply":false,"levers":[]}"#).contains("charger"));
    let ready = r#"{"playing":false,"lampSupply":true,"levers":[]}"#;
    assert_eq!(reason(ready), "");
    assert!(super::tests_panel::can_test(Some(&live(ready))));
}
