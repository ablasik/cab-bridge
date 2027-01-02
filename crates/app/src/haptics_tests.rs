//! The page as the owner uses it. The desk is made up: nothing is sent anywhere.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cab_bridge::commands::controller::{CurveCommand, CurveRequest};
use cab_bridge_scene::Side;
use egui::{Event, Key, Modifiers, vec2};
use egui_kittest::kittest::Queryable as _;

use crate::haptics_curve::library;
use crate::page::Page;
use crate::prefs::Theme;
use crate::testing::{Language, Window, picture, window};

const TEST: &str = "Test 5 s · 25 %";
const APPLY: &str = "Apply for session";

const LIVE: &str = r#"{"revision":7,"lampSupply":true,"powerBoard":true,"playing":false,"levers":[
    {"raw":8192,"value":8192,"status":1,"temperature":35,"motor":3},
    {"raw":0,"value":0,"status":1,"temperature":35,"motor":3}]}"#;

/// Every request the page sent.
type Sent = Arc<Mutex<Vec<CurveRequest>>>;

fn mode(request: &CurveRequest) -> &'static str {
    match request.command {
        CurveCommand::Trial(_) => "trial",
        CurveCommand::Apply(_) => "apply",
        CurveCommand::Stop => "stop",
    }
}

fn desk(language: Language) -> (Window, Sent) {
    let mut window = window(language, Page::Haptics);
    let sent = Sent::default();
    let log = Arc::clone(&sent);
    window
        .state_mut()
        .pages
        .haptics
        .device
        .send_with(Arc::new(move |_, r| {
            log.lock().unwrap().push(r.clone());
            Ok(())
        }));
    // Without a port the app does not ask the desk, so the made-up answers stay.
    window.state().link.change(|v| {
        v.port = None;
        // The app may have asked for them already, and got nothing.
        v.live = serde_json::from_str(LIVE).ok();
    });
    // Tall enough to click everything without scrolling.
    window.set_size(vec2(1600.0, 1500.0));
    window.run();
    (window, sent)
}

/// The requests once `n` of them arrived.
fn sent(sent: &Sent, n: usize) -> Vec<CurveRequest> {
    let since = Instant::now();
    while sent.lock().unwrap().len() < n && since.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(30));
    sent.lock().unwrap().clone()
}

fn modes(log: &Sent, n: usize) -> Vec<&'static str> {
    sent(log, n).iter().map(mode).collect()
}

fn click(window: &mut Window, label: &str) {
    window.get_all_by_label(label).last().unwrap().click();
    window.run();
}

/// The button of the page, then the one of the question, which has the same name.
fn confirm(window: &mut Window, label: &str) {
    click(window, label);
    click(window, label);
}

fn press(window: &mut Window, key: Key) {
    window.key_press(key);
    window.run();
}

fn active(window: &mut Window, custom: u32, trial: u32) {
    window.state().link.change(|v| {
        let live = v.live.as_mut().unwrap();
        (live.custom_mask, live.trial_mask) = (custom, trial);
    });
    window.run();
}

fn haptics(window: &Window) -> &super::Haptics {
    &window.state().pages.haptics
}

#[test]
fn a_trial_is_sent_only_after_the_question_with_the_revision_of_the_click() {
    let (mut window, log) = desk(Language::English);
    click(&mut window, TEST);
    window.get_by_label(
        "Release the lever and clear its travel. Test at 25 % for up to five seconds?",
    );
    assert_eq!(
        sent(&log, 0),
        [] as [cab_bridge::commands::controller::CurveRequest; 0]
    );
    press(&mut window, Key::Escape);
    assert!(haptics(&window).question.is_none());
    assert_eq!(
        sent(&log, 0),
        [] as [cab_bridge::commands::controller::CurveRequest; 0]
    );
    confirm(&mut window, TEST);
    let requests = sent(&log, 1);
    let CurveCommand::Trial(curve) = &requests[0].command else {
        panic!("{:?} is no trial", requests[0]);
    };
    assert_eq!((requests[0].lever, curve.revision), (0, 7));
    assert!((2..=80).contains(&curve.points.len()));
}

#[test]
fn a_desk_that_changed_or_a_game_that_started_refuses_the_confirmed_curve() {
    let (mut window, log) = desk(Language::English);
    click(&mut window, APPLY);
    window.state().link.change(|v| {
        v.config.as_mut().unwrap().revision = Some(8);
        v.live.as_mut().unwrap().revision = Some(8);
    });
    window.run();
    click(&mut window, APPLY);
    window.get_by_label("Write rejected. Check the motor and the connection.");
    assert_eq!(
        sent(&log, 0),
        [] as [cab_bridge::commands::controller::CurveRequest; 0]
    );

    click(&mut window, APPLY);
    window
        .state()
        .link
        .change(|v| v.live.as_mut().unwrap().playing = Some(true));
    window.run();
    click(&mut window, APPLY);
    assert_eq!(
        sent(&log, 0),
        [] as [cab_bridge::commands::controller::CurveRequest; 0]
    );
    // While the game runs the button does not even ask.
    click(&mut window, APPLY);
    assert!(haptics(&window).question.is_none());
    window.get_by_label("Close the game, turn off USB gamepad on the page of the desk and check the lever in Service.");
}

#[test]
fn escape_and_space_stop_a_curve_on_the_desk_and_nothing_else_takes_them() {
    let (mut window, log) = desk(Language::English);
    press(&mut window, Key::Escape);
    press(&mut window, Key::Space);
    assert_eq!(
        sent(&log, 0),
        [] as [cab_bridge::commands::controller::CurveRequest; 0]
    );
    active(&mut window, 1, 0);
    window.get_by_label("Custom curve active on this lever");
    press(&mut window, Key::Escape);
    assert_eq!(modes(&log, 1), ["stop"]);
    // A button with the keyboard focus must not act on the Space that stops.
    window.get_by_label("Undo");
    window.get_by_label("Insert point").focus();
    window.run();
    let points = haptics(&window).p.points.len();
    press(&mut window, Key::Space);
    assert_eq!(modes(&log, 2), ["stop", "stop"]);
    assert_eq!(haptics(&window).p.points.len(), points);
    click(&mut window, "Stop and restore preset · Esc");
    assert_eq!(modes(&log, 3).len(), 3);
}

/// The question about unsaved changes lies over the button that stops, and Escape is its "no" as well.
#[test]
fn escape_stops_a_curve_under_the_question_about_unsaved_changes() {
    let (mut window, log) = desk(Language::English);
    active(&mut window, 1, 0);
    click(&mut window, "Insert point");
    window.state_mut().nav.go(crate::page::Page::Levers);
    window.run();
    window.get_by_label("Save them before you go on?");
    press(&mut window, Key::Escape);
    assert_eq!(modes(&log, 1), ["stop"]);
}

/// One way to press the button that stops.
type Way = fn(&mut Window, &str);

/// Every way to stop a curve that the desk took, while `change` keeps the desk from showing it.
fn stops_unseen(change: fn(&mut crate::live::View)) {
    let stop = "Stop and restore preset · Esc";
    let ways: [Way; 3] = [
        |window, _| press(window, Key::Escape),
        |window, _| press(window, Key::Space),
        click,
    ];
    for way in ways {
        let (mut window, log) = desk(Language::English);
        confirm(&mut window, APPLY);
        assert_eq!(modes(&log, 1), ["apply"]);
        window.state().link.change(change);
        window.run();
        way(&mut window, stop);
        assert_eq!(modes(&log, 2), ["apply", "stop"]);
        window.run();
        assert!(window.query_by_label(stop).is_none(), "it is stopped");
    }
}

#[test]
fn an_applied_curve_stops_before_the_desk_shows_it() {
    stops_unseen(|_| {});
}

#[test]
fn an_applied_curve_stops_when_the_state_of_the_desk_is_missing() {
    stops_unseen(|v| v.live = None);
    stops_unseen(|v| (v.config, v.live) = (None, None));
}

#[test]
fn an_applied_curve_stops_from_the_page_of_the_other_lever() {
    let (mut window, log) = desk(Language::English);
    confirm(&mut window, APPLY);
    window.state_mut().pages.haptics.start.side = Side::Brake;
    window.run();
    press(&mut window, Key::Escape);
    let requests = sent(&log, 2);
    assert_eq!(requests[1], CurveRequest::stop(0));
}

#[test]
fn a_stop_that_failed_can_be_sent_again_and_is_when_the_app_closes() {
    let (mut window, _) = desk(Language::English);
    let log = Sent::default();
    let calls = Arc::clone(&log);
    window
        .state_mut()
        .pages
        .haptics
        .device
        .send_with(Arc::new(move |_, r| {
            calls.lock().unwrap().push(r.clone());
            match r.command {
                CurveCommand::Stop => Err(cab_bridge::error::BridgeError::NotConnected),
                CurveCommand::Trial(_) | CurveCommand::Apply(_) => Ok(()),
            }
        }));
    confirm(&mut window, APPLY);
    assert_eq!(modes(&log, 1), ["apply"]);
    press(&mut window, Key::Escape);
    assert_eq!(modes(&log, 2).len(), 2);
    press(&mut window, Key::Escape);
    assert_eq!(modes(&log, 3).len(), 3);
    let app = window.state_mut();
    crate::page::Content::quit(&mut app.pages.haptics, app.link.bridge());
    assert_eq!(modes(&log, 4), ["apply", "stop", "stop", "stop"]);
}

#[test]
fn a_lost_desk_has_no_curve_to_stop() {
    use cab_bridge::events::Event::Serial;
    let (mut window, log) = desk(Language::English);
    confirm(&mut window, APPLY);
    assert_eq!(modes(&log, 1), ["apply"]);
    let gone = cab_bridge::events::SerialConnectionPayload {
        connected: false,
        port: None,
    };
    // Also when the page is not open: the next desk is not told to stop what it never had.
    window.state_mut().nav.go(Page::Desk);
    window.run();
    window.state().link.bridge().emit(&Serial(gone));
    eframe::App::on_exit(window.state_mut());
    assert_eq!(modes(&log, 1), ["apply"]);
    window.state_mut().nav.go(Page::Haptics);
    window.run();
    press(&mut window, Key::Escape);
    assert_eq!(modes(&log, 1), ["apply"]);
}

#[test]
fn a_question_about_the_motor_goes_away_with_the_desk() {
    let (mut window, _) = desk(Language::English);
    click(&mut window, APPLY);
    assert!(haptics(&window).question.is_some());
    let gone = cab_bridge::events::SerialConnectionPayload {
        connected: false,
        port: None,
    };
    let bridge = &window.state().link.bridge();
    bridge.emit(&cab_bridge::events::Event::Serial(gone));
    window.run();
    assert!(haptics(&window).question.is_none());
}

#[test]
fn leaving_the_page_and_the_window_end_a_trial_and_an_applied_curve_stays() {
    let (mut window, log) = desk(Language::English);
    confirm(&mut window, TEST);
    assert_eq!(modes(&log, 1), ["trial"]);
    window.event(Event::WindowFocused(false));
    window.run();
    assert_eq!(modes(&log, 2), ["trial", "stop"]);
    window.event(Event::WindowFocused(true));

    confirm(&mut window, TEST);
    assert_eq!(modes(&log, 3).last(), Some(&"trial"));
    window.state_mut().nav.go(Page::Desk);
    window.run();
    assert_eq!(modes(&log, 4).last(), Some(&"stop"));

    window.state_mut().nav.go(Page::Haptics);
    window.run();
    confirm(&mut window, APPLY);
    assert_eq!(modes(&log, 5).last(), Some(&"apply"));
    window.event(Event::WindowFocused(false));
    window.run();
    window.state_mut().nav.go(Page::Desk);
    window.run();
    assert_eq!(modes(&log, 5).len(), 5, "for the session");
    // The app closes: then the desk is told to drop it.
    let app = window.state_mut();
    crate::page::Content::quit(&mut app.pages.haptics, app.link.bridge());
    assert_eq!(modes(&log, 6).last(), Some(&"stop"));
}

#[test]
fn a_question_about_the_motor_goes_away_with_the_focus() {
    let (mut window, log) = desk(Language::English);
    click(&mut window, TEST);
    window.event(Event::WindowFocused(false));
    window.run();
    assert!(haptics(&window).question.is_none());
    assert_eq!(
        sent(&log, 0),
        [] as [cab_bridge::commands::controller::CurveRequest; 0]
    );
}

#[test]
fn points_detents_undo_and_the_library() {
    let (mut window, _) = desk(Language::English);
    let start = haptics(&window).p.clone();
    assert_eq!(start.name, "S1 Impuls, drive");
    click(&mut window, "Insert point");
    assert_eq!(haptics(&window).p.points.len(), start.points.len() + 1);
    assert!(haptics(&window).dirty_curve());
    click(&mut window, "Undo");
    assert_eq!(haptics(&window).p, start);

    click(&mut window, "Add detent");
    assert_eq!(haptics(&window).p.detents[0].x, 1600);
    window.get_by_label(
        "New detent in the power range. Check the release simulation before activation.",
    );
    window.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    window.run();
    assert_eq!(haptics(&window).p, start);

    click(&mut window, "Save locally");
    assert_eq!(
        library(&window.state().prefs.values.curves),
        std::slice::from_ref(&start)
    );
    click(&mut window, "Assign to vehicle");
    let links = &window.state().prefs.values.curve_links;
    assert_eq!(links.values().next(), Some(&start.name));

    click(&mut window, "Towards driver");
    assert_eq!(haptics(&window).way, crate::haptics_curve::Way::Back);

    // The link brings the saved curve back.
    window.state_mut().nav.go(Page::Desk);
    window.run();
    window.state_mut().nav.go(Page::Haptics);
    window.run();
    assert_eq!(haptics(&window).p, start);

    click(&mut window, "Delete");
    click(&mut window, "Delete");
    let values = &window.state().prefs.values;
    assert!(values.curves.is_empty() && values.curve_links.is_empty());
}

/// A hand is never quite still: only a real drag moves the point, and it does not jump to the pointer.
#[test]
fn a_click_beside_a_point_chooses_it_and_moves_nothing() {
    let (mut window, _) = desk(Language::English);
    let before = haptics(&window).p.clone();
    let last = before.points.len() - 1;
    let point = &before.points[last];
    let name = format!(
        "{:.2}° · {:.2} N",
        f64::from(point.x) / 100.0,
        f64::from(point.away) / 100.0
    );
    let beside = window.get_by_label(&name).rect().center() + vec2(-8.0, 6.0);
    window.drag_at(beside);
    window.run();
    window.hover_at(beside + vec2(1.0, 1.0));
    window.run();
    window.drop_at(beside + vec2(1.0, 1.0));
    window.run();
    assert_eq!(haptics(&window).selected, last);
    assert_eq!(haptics(&window).p, before);
}

/// The field had the focus, and would put its old text back when it is left.
#[test]
fn a_dragged_force_is_not_taken_back_by_its_field() {
    let (mut window, _) = desk(Language::English);
    let at = haptics(&window).selected;
    let point = &haptics(&window).p.points[at];
    let [x, away] = [point.x, point.away].map(|v| f64::from(v) / 100.0);
    let name = format!("{x:.2}° · {away:.2} N");
    window.get_by_label("Away from driver (N)").focus();
    window.run();
    let place = window.get_by_label(&name).rect().center();
    window.hover_at(place);
    window.drag_at(place);
    window.run();
    window.hover_at(place - vec2(0.0, 30.0));
    window.run();
    window.drop_at(place - vec2(0.0, 30.0));
    window.run();
    let dragged = haptics(&window).p.points[at].away;
    assert_ne!(f64::from(dragged) / 100.0, away);
    click(&mut window, "Next point");
    assert_eq!(haptics(&window).p.points[at].away, dragged);
}

/// Typed and not yet confirmed when the next click comes.
#[test]
fn a_typed_force_is_kept_whatever_is_clicked_next() {
    for next in ["chart", "Next point", "Insert point"] {
        let (mut window, _) = desk(Language::English);
        let before = haptics(&window).p.clone();
        let at = haptics(&window).selected;
        // A new point comes before the one that is edited.
        window.state_mut().pages.haptics.simulator.seek(-19.0);
        window.get_by_label("Away from driver (N)").focus();
        window.run();
        window.key_press_modifiers(Modifiers::COMMAND, Key::A);
        window
            .get_by_label("Away from driver (N)")
            .type_text("-1.5");
        window.run();
        if next == "chart" {
            let last = &before.points[before.points.len() - 1];
            let [x, away] = [last.x, last.away].map(|v| f64::from(v) / 100.0);
            let name = format!("{x:.2}° · {away:.2} N");
            let place = window.get_by_label(&name).rect().center();
            window.hover_at(place);
            window.drag_at(place);
            window.run();
            window.drop_at(place);
            window.run();
        } else {
            click(&mut window, next);
        }
        assert_ne!(haptics(&window).selected, at, "{next}");
        let moved = before.points[at].x;
        let points = &haptics(&window).p.points;
        let changed = points.iter().find(|k| k.x == moved).unwrap();
        assert_eq!(changed.away, -150, "{next}");
        if next == "Insert point" {
            click(&mut window, "Undo");
            let now = &haptics(&window).p.points;
            assert_eq!((now.len(), now[at].away), (before.points.len(), -150));
        }
    }
}

#[test]
fn every_point_is_reached_without_the_chart() {
    let (mut window, _) = desk(Language::English);
    let start = haptics(&window).selected;
    for (label, there) in [
        ("Next point", start + 1),
        ("Previous point", start),
        ("Previous point", start - 1),
    ] {
        window.get_by_label(label).focus();
        press(&mut window, Key::Enter);
        assert_eq!(haptics(&window).selected, there);
    }
    // The focus stays on the button.
    press(&mut window, Key::Enter);
    assert_eq!(haptics(&window).selected, start - 2);
}

#[test]
fn a_point_is_dragged_and_leaving_with_changes_asks() {
    let (mut window, _) = desk(Language::English);
    let before = haptics(&window).p.clone();
    let at = before.points.iter().position(|k| k.x == 605).unwrap();
    let next = &before.points[at + 2];
    let name = format!(
        "{:.2}° · {:.2} N",
        f64::from(next.x) / 100.0,
        f64::from(next.away) / 100.0
    );
    let centre = window.get_by_label(&name).rect().center();
    window.drag_at(centre);
    window.run();
    window.hover_at(centre - vec2(0.0, 30.0));
    window.run();
    window.drop_at(centre - vec2(0.0, 30.0));
    window.run();
    assert_ne!(haptics(&window).p, before);
    assert_eq!(haptics(&window).selected, at + 2);
    window.state_mut().nav.go(Page::Desk);
    window.run();
    window.get_by_label("Save them before you go on?");
    click(&mut window, "Discard");
    assert_eq!(window.state().nav.page, Page::Desk);
}

#[test]
fn a_typed_value_is_taken_when_the_field_is_left() {
    let (mut window, _) = desk(Language::English);
    let at = haptics(&window).selected;
    let label = "Away from driver (N)";
    window.get_all_by_label(label).last().unwrap().focus();
    window.run();
    window.key_press_modifiers(Modifiers::COMMAND, Key::A);
    window
        .get_all_by_label(label)
        .last()
        .unwrap()
        .type_text("-1,5");
    window.run();
    assert_eq!(haptics(&window).p.points[at].away, -137);
    press(&mut window, Key::Enter);
    assert_eq!(haptics(&window).p.points[at].away, -150);
}

#[test]
fn a_released_lever_swings_back_and_a_file_goes_out_and_comes_in() {
    let (mut window, _) = desk(Language::English);
    // On the flank of the neutral detent: it swings back towards the middle.
    window.state_mut().pages.haptics.simulator.seek(3.0);
    window.run();
    window.get_by_label("Release lever").click();
    for _ in 0..3 {
        window.step();
    }
    assert!(haptics(&window).simulator.x() < 2.0);
    window.get_by_label("Pause").click();
    window.run();

    let file = std::env::temp_dir().join(format!("cabbridge-curve-{}.json", std::process::id()));
    let mut other = haptics(&window).p.clone();
    other.name = "Mine".into();
    std::fs::write(&file, serde_json::to_string(&other).unwrap()).unwrap();
    let app = window.state_mut();
    let v = app.link.view();
    let mut cx = crate::page::Cx {
        v: &v,
        link: &app.link,
        nav: &mut app.nav,
        draft: &mut app.draft,
        prefs: &mut app.prefs,
        desk: &mut app.desk,
        log: &app.log,
        gpu: None,
    };
    app.pages.haptics.import_file(&file, &mut cx);
    assert_eq!(app.pages.haptics.p, other);
    assert!(app.pages.haptics.dirty_curve(), "not in the library yet");
    app.pages.haptics.export_to(&file, &mut cx);
    let written = std::fs::read_to_string(&file).unwrap();
    assert_eq!(
        crate::haptics_curve::imported(&written),
        Some(other.clone())
    );
    std::fs::write(&file, "{}").unwrap();
    app.pages.haptics.import_file(&file, &mut cx);
    assert_eq!(app.pages.haptics.p, other);
    std::fs::remove_file(file).unwrap();
}

#[test]
fn it_is_drawn_in_both_themes_and_in_the_smallest_window() {
    let (mut window, _) = desk(Language::Polish);
    window.get_by_label("Edytor haptyki");
    window.set_size(vec2(1600.0, 1000.0));
    window.run();
    picture(&mut window, "haptics-light");
    window.set_size(vec2(1024.0, 600.0));
    window.run();
    picture(&mut window, "haptics-small");
    window.state_mut().prefs.values.theme = Theme::Dark;
    active(&mut window, 1, 0);
    picture(&mut window, "haptics-small-dark");
    window.set_size(vec2(1600.0, 1000.0));
    window.run();
    picture(&mut window, "haptics-dark");
}

#[test]
fn saving_with_the_keys_takes_what_is_still_being_typed() {
    let (mut window, _) = desk(Language::English);
    let label = "Away from driver (N)";
    let before = haptics(&window).p.points.clone();
    window.state_mut().pages.haptics.p.name = "Typed".into();
    window.state_mut().pages.haptics.selected = before.len() - 2;
    window.run();
    window.get_by_label(label).focus();
    window.run();
    window.key_press_modifiers(Modifiers::COMMAND, Key::A);
    window.get_by_label(label).type_text("-0.5");
    window.run();
    window.key_press_modifiers(Modifiers::COMMAND, Key::S);
    window.run();
    let saved = library(&window.state().prefs.values.curves);
    assert_eq!(saved.len(), 1);
    assert_ne!(saved[0].points, before);
    assert!(!haptics(&window).dirty_curve());
}

/// The click that leaves the field comes before the field has taken its text.
#[test]
fn the_buttons_at_the_top_take_what_is_still_being_typed() {
    let typed = |button| {
        let (mut window, _) = desk(Language::English);
        window.state_mut().pages.haptics.p.name = "Typed".into();
        let label = "Away from driver (N)";
        window.get_by_label(label).focus();
        window.run();
        window.key_press_modifiers(Modifiers::COMMAND, Key::A);
        window.get_by_label(label).type_text("-1.5");
        window.run();
        click(&mut window, button);
        window
    };
    let window = typed("Save locally");
    let at = haptics(&window).selected;
    let saved = library(&window.state().prefs.values.curves);
    assert_eq!(saved[0].points[at].away, -150);
    assert!(!haptics(&window).dirty_curve());
    // Leaving asks about it.
    let window = typed("Back");
    assert_eq!(window.state().nav.page, Page::Haptics);
    assert_eq!(haptics(&window).p.points[at].away, -150);
}

/// Otherwise a file goes out that the import refuses.
#[test]
fn a_typed_value_that_breaks_the_curve_is_not_exported() {
    let (mut window, _) = desk(Language::English);
    window.state_mut().pages.haptics.simulator.seek(20.0);
    window.run();
    click(&mut window, "Add detent");
    window.state_mut().pages.haptics.p.detents[0].force = 400;
    window.run();
    window.get_by_label("Width (°)").focus();
    window.run();
    window.key_press_modifiers(Modifiers::COMMAND, Key::A);
    window.get_by_label("Width (°)").type_text("1");
    window.run();
    click(&mut window, "Export");
    let notice = window.state().notices.last().unwrap();
    assert_eq!(notice.notice.text, "Correct the graph before testing.");
}

#[test]
fn a_typed_detent_stays_when_another_one_is_removed() {
    let (mut window, _) = desk(Language::English);
    for x in [-20.0, 20.0] {
        window.state_mut().pages.haptics.simulator.seek(x);
        window.run();
        click(&mut window, "Add detent");
    }
    let field = window.get_all_by_label("Resistance (N)").last().unwrap();
    field.focus();
    window.run();
    window.key_press_modifiers(Modifiers::COMMAND, Key::A);
    let field = window.get_all_by_label("Resistance (N)").last().unwrap();
    field.type_text("2.5");
    window.run();
    window
        .get_all_by_label("Remove detent")
        .next()
        .unwrap()
        .click();
    window.run();
    let detents = &haptics(&window).p.detents;
    assert_eq!(detents.len(), 1);
    assert_eq!((detents[0].x, detents[0].force), (2000, 250));
    click(&mut window, "Undo");
    let detents = &haptics(&window).p.detents;
    assert_eq!((detents.len(), detents[1].force), (2, 250));
}

#[test]
fn what_was_undone_comes_back_until_the_next_change() {
    let (mut window, _) = desk(Language::English);
    click(&mut window, "Insert point");
    let changed = haptics(&window).p.clone();
    let keys = |window: &mut Window, modifiers, key| {
        window.key_press_modifiers(modifiers, key);
        window.run();
    };
    keys(&mut window, Modifiers::COMMAND, Key::Z);
    assert_ne!(haptics(&window).p, changed);
    keys(&mut window, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert_eq!(haptics(&window).p, changed);
    keys(&mut window, Modifiers::COMMAND, Key::Z);
    click(&mut window, "Add detent");
    let detent = haptics(&window).p.clone();
    keys(&mut window, Modifiers::COMMAND, Key::Y);
    assert_eq!(haptics(&window).p, detent, "a new change ends it");
}
