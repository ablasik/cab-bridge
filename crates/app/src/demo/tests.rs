use egui_kittest::kittest::Queryable as _;

use super::*;
use crate::testing::{Language, picture, window};

#[test]
fn it_starts_runs_brakes_and_releases() {
    let original = State::default();
    let mut turned = original.clone();
    press(&mut turned, Part::Knob(Knob::Lights));
    assert_eq!(turned.turns, [1, 0]);
    let mut back = original.clone();
    press(&mut back, Part::Button(0));
    assert_eq!(back.lit, [60, 0]);
    let mut shunting = original;
    press(&mut shunting, Part::Button(63));
    assert!(shunting.lit.contains(&63));
    assert_eq!(sample(5.0).axes, [1.0, 0.0]);
    assert_eq!(sample(18.0).axes, [0.5, 1.0]);
    assert_eq!(sample(24.0), sample(0.0));
}

fn started(nav: &mut Nav, draft: &mut Draft) -> Demo {
    let mut demo = Demo::default();
    nav.page = Page::Settings;
    nav.start_demo = true;
    demo.view(View::default(), 100.0, nav, draft);
    assert!(demo.on && !nav.start_demo);
    assert_eq!(nav.wanted, Some(Page::Telemetry));
    nav.page = nav.wanted.take().unwrap();
    demo
}

#[test]
fn the_view_follows_the_clock_and_the_clicks() {
    let (mut nav, mut draft) = (Nav::default(), Draft::default());
    let mut demo = started(&mut nav, &mut draft);
    let v = demo.view(View::default(), 105.0, &mut nav, &mut draft);
    assert!(v.receiving() && v.game);
    assert_eq!(twin::position(&v, 0), Some(1.0));
    assert_eq!(twin::pose(&v).turns, [2, 5]);
    assert!(
        twin::pose(&v)
            .lights
            .contains(&twin::light(37, rgb(0x50_ef_91)))
    );

    demo.input(Part::Button(3));
    let v = demo.view(View::default(), 105.1, &mut nav, &mut draft);
    assert!(v.controller.is_button_pressed(3));
    let v = demo.view(View::default(), 105.5, &mut nav, &mut draft);
    assert!(!v.controller.is_button_pressed(3));
    assert_eq!(v.profile.unwrap().leds.len(), RINGS.len());

    demo.move_lever(Side::Brake, 1.0);
    let v = demo.view(View::default(), 200.0, &mut nav, &mut draft);
    assert_eq!(v.simulator.gauges["cylinder"], 4.0);
    assert_eq!(v.simulator.gauges["pipe"], 0.0);
}

#[test]
fn it_ends_by_itself_and_never_starts_beside_a_desk_or_a_game() {
    for page in [Page::Settings, Page::Vehicles, Page::Service, Page::Editor] {
        let (mut nav, mut draft) = (Nav::default(), Draft::default());
        let mut demo = started(&mut nav, &mut draft);
        nav.go(page);
        let v = demo.view(View::default(), 101.0, &mut nav, &mut draft);
        assert!(!demo.on && v.port.is_none(), "{page:?}");
    }
    let desk = View {
        port: Some("USB".into()),
        ..View::default()
    };
    let game = View {
        game: true,
        ..View::default()
    };
    let real = [desk, game];
    for real in real {
        let (mut nav, mut draft) = (Nav::default(), Draft::default());
        let mut demo = started(&mut nav, &mut draft);
        demo.view(real.clone(), 101.0, &mut nav, &mut draft);
        assert!(!demo.on);
        nav.start_demo = true;
        demo.view(real, 102.0, &mut nav, &mut draft);
        assert!(!demo.on && !nav.start_demo);
    }
    // A change of the made-up vehicle ends it and is not kept.
    let (mut nav, mut draft) = (Nav::default(), Draft::default());
    let mut demo = started(&mut nav, &mut draft);
    let v = demo.view(View::default(), 101.0, &mut nav, &mut draft);
    draft.change(&v, |p| p.locomotive = "Other".into());
    demo.view(View::default(), 102.0, &mut nav, &mut draft);
    assert!(!demo.on && !draft.dirty());
}

#[test]
fn the_window_shows_the_demo_and_leaves_it() {
    for (language, dark) in [
        (Language::Polish, false),
        (Language::Polish, true),
        (Language::English, false),
    ] {
        let mut window = window(language, crate::page::Page::Settings);
        window.state().link.change(|v| {
            (v.port, v.game) = (None, false);
        });
        window.state_mut().prefs.values.theme = if dark {
            crate::prefs::Theme::Dark
        } else {
            crate::prefs::Theme::Light
        };
        window.state_mut().nav.start_demo = true;
        window.run_steps(5);
        assert!(window.state().demo.on);
        assert_eq!(window.state().nav.page, Page::Telemetry);
        let theme = if dark { "dark" } else { "light" };
        if language == Language::English {
            window.get_by_label("Pause demo").click();
            window.run_steps(3);
            window.get_by_label("Replay demo");
            window.state_mut().nav.go(Page::Buttons);
            window.run_steps(3);
            let lit = |w: &crate::testing::Window| w.state().demo.state.lit.contains(&3);
            let before = lit(&window);
            window.get_by_label("Doors left").click();
            window.run_steps(3);
            assert_ne!(lit(&window), before);
            picture(&mut window, "demo-buttons");
            window.set_size(vec2(1024.0, 600.0));
            window.state_mut().nav.go(Page::Desk);
            window.run_steps(3);
            picture(&mut window, "demo-small");
            window.get_by_label("Exit demo").click();
            window.run_steps(3);
            assert!(!window.state().demo.on);
        } else {
            picture(&mut window, &format!("demo-{theme}"));
        }
    }
}
