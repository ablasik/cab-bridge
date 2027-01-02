use egui_kittest::kittest::Queryable as _;

use crate::page::Page;
use crate::testing::{Language, Window, picture, window};

fn draft(window: &Window) -> Option<cab_bridge::models::ControllerProfile> {
    let app = window.state();
    app.draft
        .dirty()
        .then(|| app.draft.profile(&app.link.view()).cloned())
        .flatten()
}

fn function_of(window: &Window, index: u8) -> Option<String> {
    let profile = draft(window).expect("a change");
    let button = profile.buttons.iter().find(|b| b.index == index);
    button.map(|b| b.name.clone())
}

#[test]
fn a_function_and_a_lamp_are_chosen_for_the_button() {
    let mut window = window(Language::English, Page::Buttons);
    assert_eq!(window.state().nav.button, Some(6));
    window.get_by_label("Pressing a button selects it here too.");
    picture(&mut window, "buttons-light");

    window.get_by_label("Whistle").scroll_to_me();
    window.run();
    window.get_by_label("Whistle").click();
    window.run();
    assert_eq!(function_of(&window, 6).as_deref(), Some("Whistle"));
    window.get_by_label("Now: Whistle");
    window.get_by_label("Unassign").click();
    window.run();
    window.get_by_label("Now: Not used");
    assert!(window.query_by_label("Unassign").is_none());
    assert_eq!(function_of(&window, 6), None);
    window.get_by_label("Whistle").click();
    window.run();
    window.get_by_label("Not used").scroll_to_me();
    window.run();
    window.get_by_label("Not used").click();
    window.run();
    assert_eq!(function_of(&window, 6), None);
    window.get_by_label("Spring Brake").click();
    window.run();
    let profile = draft(&window).unwrap();
    let lamp = profile.leds.iter().find(|l| l.name == "Spring Brake");
    assert_eq!(lamp.unwrap().button, Some(6));
}

#[test]
fn the_search_narrows_the_list() {
    let mut window = window(Language::English, Page::Buttons);
    window.get_by_label("Search functions").focus();
    window.run();
    window.get_by_label("Search functions").type_text("horn l");
    window.run();
    window.get_by_label("Horn Low");
    assert!(window.query_by_label("Sanding").is_none());
    assert!(window.query_by_label("Not used").is_none());
    window.get_by_label("Search functions").type_text("zzz");
    window.run();
    window.get_by_label("There is no such function.");
}

#[test]
fn a_pressed_button_is_selected() {
    let mut window = window(Language::Polish, Page::Buttons);
    // Bit 9 is the end of a lever on the desk.
    for buttons in [1u64 << 9, (1 << 9) | (1 << 62)] {
        window
            .state()
            .link
            .change(|v| v.controller.buttons = buttons);
        window.run();
    }
    assert_eq!(window.state().nav.button, Some(62));
    window.get_by_label("Co ma robić w grze");
}

#[test]
fn a_silent_desk_presses_nothing() {
    let mut window = window(Language::Polish, Page::Buttons);
    window.state().link.change(|v| {
        v.heard = None;
        v.controller.buttons = 1 << 62;
    });
    window.run();
    assert_eq!(window.state().nav.button, Some(6));
    window.state().link.change(crate::live::View::hear_a_frame);
    window.run();
    assert_eq!(window.state().nav.button, Some(62));
}

#[test]
fn a_contact_of_another_module_stands_below_the_desk() {
    let mut window = window(Language::Polish, Page::Buttons);
    window
        .state()
        .link
        .change(|v| v.controller.buttons = 1 << 20);
    window.run();
    assert_eq!(window.state().nav.button, Some(20));
    window.get_by_label("Na innych modułach");
    window.get_by_label("Nieużywane, Przycisk 20");
    window.state_mut().nav.button = Some(7);
    window.state().link.change(|v| v.heard = None);
    window.run();
    assert!(window.query_by_label("Na innych modułach").is_none());
    window.state().link.change(crate::live::View::hear_a_frame);
    window.run();
    window.get_by_label("Na innych modułach");
    window.state().link.change(|v| v.controller.buttons = 0);
    window.run();
    window.state_mut().nav.button = Some(7);
    window.run();
    assert!(window.query_by_label("Na innych modułach").is_none());
}

#[test]
fn another_controller_has_only_the_list_of_its_buttons() {
    let mut window = window(Language::English, Page::Desk);
    window.state().link.change(|v| {
        v.controller.axes = vec![0; 3];
        v.controller.buttons = 0;
    });
    window.state_mut().nav.go(Page::Buttons);
    window.run();
    assert!(window.query_by_label("Camera").is_none());
    assert!(window.query_by_label("Light").is_none());
    picture(&mut window, "buttons-other");
}

#[test]
fn pictures_in_both_themes_and_the_smallest_window() {
    let mut window = window(Language::Polish, Page::Buttons);
    picture(&mut window, "pl-light");
    window.get_by_label("Ciemny").click();
    window.run();
    picture(&mut window, "pl-dark");
    // With lamps and a button of another module.
    window.state().link.change(|v| {
        v.controller.buttons = 1 << 20;
        for led in &v.profile.as_ref().unwrap().leds {
            v.simulator.lamps.insert(led.mqtt_topic.clone(), true);
        }
    });
    window.run();
    window.get_by_label("Na innych modułach");
    picture(&mut window, "pl-dark-others");
    window.set_size(egui::vec2(1024.0, 600.0));
    window.run();
    picture(&mut window, "pl-small-others");
    window.get_by_label("Jasny").click();
    window.state_mut().nav.button = Some(6);
    window.run();
    picture(&mut window, "pl-small");
    window.get_by_label("Ciemny").click();
    window.set_size(egui::vec2(1280.0, 720.0));
    window.run();
    picture(&mut window, "pl-1280");
}
