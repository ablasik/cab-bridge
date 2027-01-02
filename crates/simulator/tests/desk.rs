//! The whole firmware: a driver uses the desk, the app and the page ask it.
#![expect(clippy::indexing_slicing, reason = "a test ends at its first fault")]

use cab_bridge_firmware::buttons::Buttons;
use cab_bridge_firmware::config::{Config, Language, Layout, Theme};
use cab_bridge_firmware::drawing::channels;
use cab_bridge_firmware::feels::Feel;
use cab_bridge_firmware::hardware::LampPower;
use cab_bridge_firmware::http::Status;
use cab_bridge_firmware::lever::{LeverKind, Position, Source};
use cab_bridge_firmware::module::{ModuleId, ModuleSet, Place, Side};
use cab_bridge_firmware::state::LeverStatus;
use cab_bridge_simulator::bench::World;
use cab_bridge_simulator::whole::{Whole, body};

const DRIVE: ModuleId = ModuleId::LEFT_FIRST;
const BRAKE: ModuleId = ModuleId::new(Side::Right, Place::First);

fn put(desk: &mut Whole, id: ModuleId, degrees: f64) {
    desk.world().hand(id).degrees = degrees;
    desk.go(300);
}

fn status(desk: &mut Whole, lever: usize) -> LeverStatus {
    desk.station.desk().state().levers[lever].status
}

/// A desk whose levers were calibrated as the owner does it, with English texts and CabBridge on the cable.
fn ready() -> Whole {
    let mut desk = Whole::new(World::new(true));
    desk.world().cable.open = true;
    desk.wait("levers", |desk| {
        status(desk, 1) == LeverStatus::NotCalibrated
    });
    for (lever, id) in [(0, DRIVE), (1, BRAKE)] {
        for (point, degrees) in [("low", -44.3), ("high", 44.3)] {
            put(&mut desk, id, degrees);
            let form = format!("lever={lever}&point={point}");
            let answer = desk.ask("POST", "/api/calibrate", &form);
            assert_eq!(body(&answer), "OK");
        }
    }
    put(&mut desk, DRIVE, 0.0);
    put(&mut desk, BRAKE, -44.3);
    desk.hear("$T,en");
    desk.go(200);
    desk
}

fn axis(desk: &mut Whole, lever: usize) -> Option<Position> {
    desk.station.desk().state().axes[lever]
}

#[test]
fn a_new_desk_finds_its_modules_and_works_after_the_calibration() {
    let mut desk = ready();
    let config = desk.station.desk().config.clone();
    assert_eq!(config.layout, Layout::Platform);
    let kinds = config.used().map(|used| used.lever.kind);
    assert_eq!(
        kinds.collect::<Vec<_>>(),
        [LeverKind::Drive, LeverKind::Brake]
    );
    let state = desk.station.desk().state();
    assert_eq!(
        state.modules,
        ModuleSet::from(DRIVE) | ModuleSet::from(BRAKE)
    );
    assert!(state.supply.lamps && state.board.power && state.lost.is_empty());
    assert_eq!(axis(&mut desk, 0), Some(Position::NEUTRAL));
    assert_eq!(axis(&mut desk, 1), Some(Position::MIN));
    put(&mut desk, DRIVE, 44.3);
    assert_eq!(axis(&mut desk, 0), Some(Position::MAX));
    assert_eq!(desk.world().faults, [] as [std::string::String; 0]);
}

#[test]
fn everything_is_still_there_after_a_restart() {
    let mut desk = ready();
    let before = desk.station.desk().config.clone();
    desk.restart();
    assert_eq!(desk.station.desk().config, before);
    desk.wait("levers", |desk| status(desk, 0) == LeverStatus::Ok);
    put(&mut desk, DRIVE, 20.0);
    assert!(axis(&mut desk, 0) > Some(Position::NEUTRAL));
}

/// A save that broke off leaves the copy before it.
#[test]
fn a_broken_copy_of_the_settings_is_left_out() {
    let mut desk = ready();
    let before = desk.station.desk().config.clone();
    desk.station.desk().config.gamepad = true;
    desk.station.desk().save();
    let newest = (0..2).find(|slot| {
        let mut other = desk.world().clone();
        other.flash[*slot][20] ^= 1;
        Whole::new(other).station.desk().config == before
    });
    assert!(newest.is_some());
}

#[test]
fn lever_buttons_and_lamps_go_through() {
    let mut desk = ready();
    desk.world().press(0, true);
    desk.go(60);
    let frame = desk.station.desk().state().frame;
    assert!(frame.contains("|B,0000000000000100|"), "{frame}");
    desk.hear("$B,0000000000000100");
    desk.go(50);
    assert_eq!(desk.world().chips.lit(), 1 << 3);
    assert_eq!(desk.world().lamp_power, LampPower::Full);
    // Three seconds without a word from the app.
    desk.go(3100);
    assert_eq!(desk.world().chips.lit(), 0);
}

#[test]
fn a_bouncing_contact_is_one_press() {
    let mut desk = ready();
    let mut presses = 0;
    let mut was = false;
    for i in 0..121 {
        // It closes and opens every 3 ms, and stays closed after the last time.
        desk.world().press(1, i % 2 == 0 || i > 20);
        desk.go(3);
        let buttons = desk.station.desk().state().buttons;
        let is = buttons.contains(Buttons::ACKNOWLEDGE);
        presses += usize::from(is && !was);
        was = is;
    }
    assert_eq!((presses, was), (1, true));
}

#[test]
fn a_weak_charger_switches_lamps_and_motors_off() {
    let mut desk = ready();
    desk.world().vbus = 5000;
    desk.go(200);
    assert_eq!(desk.world().lamp_power, LampPower::Off);
    assert_eq!(status(&mut desk, 0), LeverStatus::NoPower);
    assert!(!desk.world().ribbons.chip(DRIVE).drives());
    desk.wait("warning", |desk| desk.screen().contains("Charger too weak"));
    desk.world().vbus = 20_000;
    desk.wait("levers", |desk| status(desk, 0) == LeverStatus::Ok);
}

#[test]
fn a_function_is_chosen_and_confirmed_on_the_screen() {
    let mut desk = ready();
    let controls = |desk: &mut Whole| {
        desk.hear("$M,0,p,0,on,Cab active");
        desk.hear("$M,1,e,1,off,Pantographs");
        desk.hear("$S,1");
    };
    controls(&mut desk);
    desk.go(100);
    assert!(desk.screen().contains("Controls"), "{}", desk.screen());
    desk.push_menu(60);
    assert!(desk.screen().contains(">Cab active"), "{}", desk.screen());
    desk.turn_menu(1);
    assert!(desk.screen().contains(">Pantographs"));
    desk.said();
    desk.push_menu(60);
    assert!(desk.screen().contains("Choose a value"));
    controls(&mut desk);
    desk.turn_menu(2);
    controls(&mut desk);
    desk.push_menu(60);
    assert!(
        desk.screen().contains("Confirm command"),
        "{}",
        desk.screen()
    );
    desk.push_menu(60);
    let said = desk.said().join(" ");
    for action in ["$E,1,E|", "$E,1,T,1|", "$E,1,P|"] {
        assert!(said.contains(action), "{action} in {said}");
    }
    assert!(!said.contains(",B|"));
}

/// The first page: the vehicle, the levers by what they do, and a fault with what helps.
#[test]
fn the_first_page_tells_whether_the_desk_is_ready() {
    let mut desk = ready();
    let screen = desk.screen();
    assert!(screen.contains("Waiting for the game"), "{screen}");
    // The app names its game and what it needs. Its last word does not stay when it is silent.
    desk.hear("$H,Waiting for SimRail,Enable External input in SimRail");
    desk.go(200);
    let screen = desk.screen();
    assert!(screen.contains("Waiting for SimRail"), "{screen}");
    assert!(screen.contains("Enable External input"), "{screen}");
    desk.go(4000);
    let screen = desk.screen();
    assert!(!screen.contains("SimRail"), "{screen}");
    let game = |desk: &mut Whole| {
        for line in [
            "$S,1",
            "$V,E186 / EU43 (Traxx MS)",
            "$M,0,p,0,on,Cab active",
        ] {
            desk.hear(line);
        }
        desk.go(200);
        desk.screen()
    };
    let screen = game(&mut desk);
    for text in [
        "E186 / EU43 (Traxx MS)",
        "Ready to drive",
        "Drive",
        "Brake",
        "USB",
    ] {
        assert!(screen.contains(text), "{text}: {screen}");
    }
    assert!(!screen.contains("Lever"), "{screen}");
    // A press goes on to the functions, a long one comes back.
    desk.push_menu(60);
    assert!(desk.screen().contains(">Cab active"), "{}", desk.screen());
    desk.push_menu(900);
    desk.push_menu(900);
    assert!(game(&mut desk).contains("Ready to drive"));

    desk.world().ribbons.cut(Side::Right, true);
    desk.go(2000);
    let screen = game(&mut desk);
    assert!(screen.contains("Right module 1 does not work"), "{screen}");
    assert!(screen.contains("Check the ribbon"), "{screen}");
    assert!(!screen.contains("Ready to drive"), "{screen}");
    // The game keeps the last place of the brake, the screen does not pass it off as a reading.
    assert!(screen.contains("0%--"), "{screen}");
    picture(&mut desk, "Dark-fault");
    desk.station.desk().config.theme = Theme::Light;
    game(&mut desk);
    picture(&mut desk, "Light-fault");

    // Without the app the name of the vehicle is old.
    desk.go(3500);
    let screen = desk.screen();
    assert!(!screen.contains("E186"), "{screen}");
    assert!(screen.starts_with("|CabBridge|"), "{screen}");
}

/// Several levers of one kind get a number, others need none.
#[test]
fn levers_are_called_by_what_they_do() {
    let mut config = Config::new(Layout::Platform);
    let names = |config: &Config| [0, 1, 2].map(|number| config.lever_name(number));
    config.language = Language::Polish;
    config.set_source(1, Some(Source::Module(BRAKE)));
    assert_eq!(names(&config)[..2], ["Jazda", "Hamulec"].map(String::from));
    let second = ModuleId::new(Side::Right, Place::Second);
    config.set_source(2, Some(Source::Module(second)));
    assert_eq!(
        names(&config),
        ["Jazda", "Hamulec 1", "Hamulec 2"].map(String::from)
    );
    config.set_source(1, None);
    assert_eq!(
        names(&config),
        ["Jazda", "Dźwignia 2", "Hamulec"].map(String::from)
    );
}

#[test]
fn a_long_list_scrolls_with_the_chosen_function() {
    let mut desk = ready();
    let names = [
        "Pantograph front",
        "Cab activation",
        "Signal lights",
        "Reset converter",
        "Cruise control",
        "Brake regime",
        "Window heating",
        "ETCS isolation",
    ];
    // The game says it again and again, else the desk takes it for ended.
    let tell = |desk: &mut Whole| {
        for (i, name) in names.iter().enumerate() {
            let value = ["on", "off", "Low", "?"][i % 4];
            desk.hear(&format!("$M,{i},e,0,{value},{name}"));
        }
        desk.hear(&format!("$S,{}", names.len() - 1));
    };
    tell(&mut desk);
    desk.go(100);
    desk.push_menu(60);
    let shown = |desk: &mut Whole| -> Vec<usize> {
        let screen = desk.screen();
        (0..names.len())
            .filter(|i| screen.contains(names[*i]))
            .collect()
    };
    assert_eq!(shown(&mut desk), [0, 1, 2, 3, 4], "{}", desk.screen());
    for (at, name) in names.iter().enumerate().skip(1) {
        tell(&mut desk);
        desk.turn_menu(1);
        desk.go(100);
        let screen = desk.screen();
        assert!(screen.contains(&format!(">{name}")), "{at}: {screen}");
        if at == 4 {
            assert_eq!(shown(&mut desk), [2, 3, 4, 5, 6], "{screen}");
        }
    }
    assert_eq!(shown(&mut desk), [3, 4, 5, 6, 7], "{}", desk.screen());
}

/// A text that is too wide ends in dots, and here the end names the button to press.
#[test]
fn the_calibration_shows_its_whole_texts() {
    let whole = |desk: &mut Whole, part: &str| {
        desk.go(100);
        let screen = desk.screen();
        assert!(screen.contains(part), "{part}: {screen}");
        assert!(!screen.contains(".."), "{screen}");
    };
    // The row in the settings, the module of the lever, its feel and its steps.
    let levers = [
        (0, DRIVE, Feel::S1, 2),
        (0, DRIVE, Feel::S2, 3),
        (0, DRIVE, Feel::S4, 2),
        (4, BRAKE, Feel::S10, 2),
    ];
    for (language, word) in [(Language::Polish, "Krok"), (Language::English, "Step")] {
        for (row, id, feel, steps) in levers {
            let mut desk = ready();
            let config = &mut desk.station.desk().config;
            config.language = language;
            let lever = config.levers[row / 4].as_mut().unwrap();
            lever.change_feel(Some(feel));
            desk.turn_menu(5);
            desk.push_menu(60);
            desk.turn_menu(row.try_into().unwrap());
            desk.push_menu(60);
            for (step, degrees) in (1..=steps).zip([-44.3, 44.3, 44.3]) {
                whole(&mut desk, &format!("{word} {step}/{steps}"));
                put(&mut desk, id, degrees);
                desk.push_menu(60);
            }
            if steps == 3 {
                // The zero was not in the middle.
                whole(
                    &mut desk,
                    language.say("Zero za blisko", "Neutral too near"),
                );
            }
        }
    }
}

#[test]
fn a_lever_is_calibrated_on_the_screen() {
    let mut desk = ready();
    desk.turn_menu(5);
    assert!(desk.screen().contains("Settings"));
    desk.push_menu(60);
    assert!(
        desk.screen().contains(">Calibration done"),
        "{}",
        desk.screen()
    );
    desk.push_menu(60);
    put(&mut desk, DRIVE, -44.3);
    assert!(desk.screen().contains("Brake all the way"));
    desk.push_menu(60);
    put(&mut desk, DRIVE, 44.3);
    assert!(desk.screen().contains("Apply full throttle"));
    desk.push_menu(60);
    assert!(
        desk.screen().contains("Calibration saved"),
        "{}",
        desk.screen()
    );
    // Cancelled, everything stays as it was.
    let before = desk.station.desk().config.clone();
    desk.push_menu(60);
    put(&mut desk, DRIVE, 10.0);
    desk.push_menu(60);
    desk.push_menu(900);
    assert_eq!(desk.station.desk().config, before);
}

#[test]
fn the_screen_goes_dark_and_comes_back() {
    let mut desk = ready();
    let bright = desk.station.desk().config.brightness;
    assert_eq!(desk.world().screen_light, bright);
    desk.go(601_000);
    assert_eq!(desk.world().screen_light.get(), 0);
    let page = desk.screen();
    desk.turn_menu(1);
    assert_eq!(desk.world().screen_light, bright);
    assert_eq!(desk.screen(), page, "the first use only lights it");
}

/// What the display got over its wire is the picture, whatever was left out on the way.
#[test]
fn the_display_shows_the_whole_picture() {
    let mut desk = ready();
    for _ in 0..6 {
        desk.turn_menu(1);
        desk.go(200);
        let shown = desk.world().panel.clone();
        let screen = desk.station.screen().unwrap();
        let wrong = screen.canvas().pixels().iter().zip(&shown);
        assert_eq!(wrong.filter(|(a, b)| a != b).count(), 0);
    }
}

/// The picture of the screen as a file, for a look at it: `PICTURES=folder`.
fn picture(desk: &mut Whole, name: &str) {
    let Some(folder) = std::env::var_os("PICTURES") else {
        return;
    };
    let Some(screen) = desk.station.screen() else {
        return;
    };
    let mut file = b"P6 480 320 255\n".to_vec();
    for pixel in screen.canvas().pixels() {
        file.extend(channels(*pixel));
    }
    let file_name = std::path::Path::new(&folder).join(name);
    let written = std::fs::write(file_name.with_extension("ppm"), file);
    assert!(written.is_ok(), "{written:?}");
}

/// Every page and question in both themes. Nothing of one theme stays when the other one is chosen.
#[test]
fn every_page_is_drawn_in_both_themes() {
    let mut desk = ready();
    let play = |desk: &mut Whole| {
        for line in [
            "$M,0,p,0,,Battery on",
            "$M,1,p,0,on,Cab active",
            "$M,2,p,1,,Lower panto",
            "$M,3,e,0,?,Lights",
            "$M,4,e,1,Front,Pantographs",
            "$M,5,p,0,off,Wipers",
            "$S,5",
            "$V,36WEd Impuls 2",
        ] {
            desk.hear(line);
        }
        desk.go(100);
    };
    let mut corners = Vec::new();
    for theme in [Theme::Dark, Theme::Light] {
        desk.station.desk().config.theme = theme;
        let mut show = |desk: &mut Whole, name: &str| {
            desk.go(100);
            picture(desk, &format!("{theme:?}-{name}"));
            let pixels = desk.station.screen().unwrap().canvas().pixels();
            corners.push([pixels[0], pixels[479], pixels[319 * 480 + 479]]);
        };
        show(&mut desk, "waiting");
        play(&mut desk);
        show(&mut desk, "home");
        desk.turn_menu(1);
        play(&mut desk);
        show(&mut desk, "controls");
        desk.push_menu(60);
        desk.turn_menu(1);
        play(&mut desk);
        show(&mut desk, "chosen");
        desk.turn_menu(3);
        desk.push_menu(60);
        play(&mut desk);
        show(&mut desk, "value");
        desk.push_menu(900);
        desk.turn_menu(-2);
        desk.push_menu(60);
        play(&mut desk);
        show(&mut desk, "confirm");
        desk.push_menu(900);
        desk.push_menu(900);
        desk.go(4000);
        for page in ["status", "levers", "buttons", "settings"] {
            desk.turn_menu(1);
            show(&mut desk, page);
        }
        desk.push_menu(60);
        show(&mut desk, "calibration");
        desk.push_menu(60);
        show(&mut desk, "calibrating");
        desk.push_menu(900);
        desk.turn_menu(3);
        desk.push_menu(60);
        show(&mut desk, "force");
        desk.push_menu(900);
        desk.turn_menu(30);
        show(&mut desk, "end");
        desk.turn_menu(-30);
        desk.push_menu(900);
        desk.turn_menu(-9);
        desk.go(100);
    }
    let (dark, light) = corners.split_at(corners.len() / 2);
    for (pictures, other) in [(dark, light), (light, dark)] {
        assert!(pictures.iter().all(|corners| *corners == pictures[0]));
        assert!(pictures[0].iter().zip(&other[0]).all(|(a, b)| a != b));
    }
}

#[test]
fn the_app_reads_settings_and_state() {
    let mut desk = ready();
    let config = body(&desk.ask("GET", "/api/config", ""));
    let config: serde_json::Value = serde_json::from_str(&config).unwrap();
    assert_eq!(config["levers"][0]["points"], 7);
    assert_eq!(config["levers"][0]["zone"], 7.0);
    assert_eq!([&config["layout"], &config["gamepad"]], [1, 0]);
    let state = body(&desk.ask("GET", "/api/state", ""));
    let state: serde_json::Value = serde_json::from_str(&state).unwrap();
    assert_eq!(state["levers"][0]["status"], 1);
    assert_eq!(state["levers"][0]["motor"], 3);
    assert_eq!(state["levers"][0]["value"], 8192);
    assert!(state["levers"][2].get("motor").is_none() && state.get("vehicle").is_none());
    assert_eq!(state["buttons"], "0000000000000000");
}

#[test]
fn only_the_app_and_the_page_may_change_something() {
    let mut desk = ready();
    let foreign = "POST /api/calibrate HTTP/1.1\r\nHost: 192.168.7.1\r\nContent-Length: 19\r\n\r\nlever=0&point=reset";
    assert_eq!(desk.send(foreign, false).status(), Status::Forbidden);
    let renamed = "GET /api/config HTTP/1.1\r\nHost: evil.example\r\n\r\n";
    assert_eq!(desk.send(renamed, false).status(), Status::Forbidden);

    // Over the home network the desk asks for its password.
    desk.go(1000);
    let key = desk.station.desk().config.network.key.clone();
    assert_eq!(key.len(), 12);
    let home = "GET /api/config HTTP/1.1\r\nHost: cabbridge.local\r\n";
    assert_eq!(
        desk.send(&format!("{home}\r\n"), true).status(),
        Status::Unauthorized
    );
    let with_key = format!("{home}X-CabBridge-Key: {key}\r\n\r\n");
    assert_eq!(desk.send(&with_key, true).status(), Status::Ok);
    let wrong = format!("{home}X-CabBridge-Key: {}\r\n\r\n", key.to_uppercase());
    assert_eq!(desk.send(&wrong, true).status(), Status::Unauthorized);
}

#[test]
fn a_game_keeps_the_settings_as_they_are() {
    let mut desk = ready();
    let before = desk.station.desk().config.clone();
    desk.hear("$S,1");
    let answer = desk.ask("POST", "/api/calibrate", "lever=0&point=reset");
    assert_eq!(answer.status(), Status::BadRequest);
    let answer = desk.ask("POST", "/save", "layout=1&was=1");
    assert!(body(&answer).contains("Close the game first"));
    let answer = desk.ask(
        "POST",
        "/api/lever",
        "lever=0&zone=7&emergency=14.5&brake=1",
    );
    assert_eq!(answer.status(), Status::BadRequest);
    assert_eq!(desk.station.desk().config, before);
}

/// It is as before then, and the same again works.
#[test]
fn what_the_flash_refuses_can_be_tried_again() {
    let mut desk = ready();
    desk.station.desk().config.network.name = b"home".iter().copied().collect();
    for (path, form) in [
        ("/api/lever", "lever=0&zone=9&emergency=14.5&brake=0"),
        ("/api/calibrate", "lever=0&point=reset"),
        ("/wifi/key", ""),
        ("/wifi/forget", ""),
    ] {
        let before = desk.station.desk().config.clone();
        desk.world().flash_refuses = 1;
        let answer = body(&desk.ask("POST", path, form));
        assert!(answer.contains("could not be stored"), "{path}: {answer}");
        assert_eq!(desk.station.desk().config, before, "{path}");
        let answer = desk.ask("POST", path, form);
        assert_eq!(answer.status(), Status::Ok, "{path}");
        assert_ne!(desk.station.desk().config, before, "{path}");
    }
}

/// The answer brings the new revision, or the next save would be one of an old form.
#[test]
fn a_form_that_the_flash_refuses_can_be_saved_again() {
    let mut desk = ready();
    let before = desk.station.desk().config.clone();
    let mut revision = desk.station.desk().revision().to_string();
    for (path, form) in [
        ("/point", "lever=0&point=low&source0=6&brake0=0"),
        ("/save", "layout=1&was=1"),
    ] {
        desk.world().flash_refuses = 1;
        let form = format!("{form}&revision={revision}");
        let answer = body(&desk.ask("POST", path, &form));
        assert!(answer.contains("could not be stored"), "{path}: {answer}");
        assert_eq!(desk.station.desk().config, before);
        desk.go(1000);
        let new = answer.split("value=\"").nth(1).unwrap();
        revision = new.split('"').next().unwrap().to_owned();
    }
    let form = format!("layout=1&was=1&revision={revision}");
    let answer = body(&desk.ask("POST", "/save", &form));
    assert!(answer.contains("class=\"ok stay\""), "{answer}");
}

#[test]
fn a_setting_on_the_screen_that_the_flash_refuses_can_be_chosen_again() {
    const REFUSED: &str = "Not saved, try again";
    let mut desk = ready();
    desk.turn_menu(5);
    desk.push_menu(60);
    // The type of the first lever, then the theme, then the gamepad above the last line.
    let kind = |desk: &mut Whole| desk.station.desk().config.lever(0).unwrap().kind;
    desk.turn_menu(2);
    for (refuses, now) in [(1, LeverKind::Drive), (0, LeverKind::Brake)] {
        desk.push_menu(60);
        desk.turn_menu(1);
        desk.world().flash_refuses = refuses;
        desk.push_menu(60);
        assert_eq!(kind(&mut desk), now);
        assert_eq!(desk.screen().contains(REFUSED), refuses == 1);
    }
    desk.turn_menu(8);
    for (refuses, now) in [(1, Theme::Dark), (0, Theme::Light)] {
        desk.world().flash_refuses = refuses;
        desk.push_menu(60);
        assert_eq!(desk.station.desk().config.theme, now);
        assert_eq!(desk.screen().contains(REFUSED), refuses == 1);
    }
    // No module for the first lever any more.
    let before = desk.station.desk().config.clone();
    desk.turn_menu(-9);
    desk.push_menu(60);
    desk.turn_menu(-1);
    desk.world().flash_refuses = 1;
    desk.push_menu(60);
    assert!(desk.screen().contains(REFUSED), "{}", desk.screen());
    assert_eq!(desk.station.desk().config, before);
    desk.turn_menu(40);
    desk.turn_menu(-1);
    desk.world().flash_refuses = 1;
    desk.push_menu(60);
    assert!(desk.screen().contains(REFUSED), "{}", desk.screen());
    desk.go(1000);
    assert!(!desk.station.desk().config.gamepad);
    assert!(desk.station.desk().restarts().is_none());
}

#[test]
fn a_step_of_the_calibration_that_the_flash_refuses_is_done_again() {
    const REFUSED: &str = "Not saved, try again";
    let mut desk = ready();
    let before = desk.station.desk().config.clone();
    desk.turn_menu(5);
    desk.push_menu(60);
    desk.push_menu(60);
    put(&mut desk, DRIVE, -40.0);
    for refuses in [1, 0] {
        assert!(desk.screen().contains("Brake all the way"));
        desk.world().flash_refuses = refuses;
        desk.push_menu(60);
    }
    assert!(desk.screen().contains("Apply full throttle"));
    // Cancelled: the first step is stored already.
    desk.world().flash_refuses = 1;
    desk.push_menu(900);
    assert!(desk.screen().contains(REFUSED), "{}", desk.screen());
    desk.push_menu(900);
    assert_eq!(desk.station.desk().config, before);
}

/// Nothing was changed, so nothing has to be put back.
#[test]
fn a_flash_that_always_refuses_does_not_keep_the_driver_in_the_calibration() {
    let mut desk = ready();
    desk.turn_menu(5);
    desk.push_menu(60);
    desk.push_menu(60);
    put(&mut desk, DRIVE, -40.0);
    desk.world().flash_refuses = 9;
    desk.push_menu(60);
    assert!(desk.screen().contains("Brake all the way"));
    // The notice has less room here than in the settings, and dots stand for what is cut.
    for language in [Language::Polish, Language::English] {
        desk.station.desk().config.language = language;
        desk.go(1000);
        let screen = desk.screen();
        let notice = language.say("Nie zapisano, ponów", "Not saved, try again");
        assert!(screen.contains(notice), "{screen}");
    }
    desk.push_menu(900);
    assert!(!desk.screen().contains("Brake all the way"));
}

#[test]
fn the_lamps_of_a_game_are_not_tested() {
    let mut desk = ready();
    desk.hear("$S,1");
    let answer = desk.ask("POST", "/lamps", "count=5");
    assert!(body(&answer).contains("Close the game first"));
    let answer = desk.ask("POST", "/lamps", "count=0");
    assert!(!body(&answer).contains("Close the game first"));
}

/// Without power a module tells no angle.
#[test]
fn a_sweep_takes_no_missing_reading_for_an_end() {
    let mut desk = ready();
    let ends = |desk: &mut Whole| {
        let lever = *desk.station.desk().config.lever(0).unwrap();
        [lever.low.unwrap().0, lever.high.unwrap().0]
    };
    let before = ends(&mut desk);
    let full = desk.world().vbus;
    desk.station.desk().start_sweep();
    put(&mut desk, DRIVE, -44.3);
    put(&mut desk, DRIVE, 44.3);
    desk.world().vbus = 0;
    desk.go(1000);
    assert_ne!(status(&mut desk, 0), LeverStatus::Ok);
    desk.world().vbus = full;
    desk.wait("the end", |desk| !desk.station.desk().sweeping());
    let after = ends(&mut desk);
    for (before, after) in before.into_iter().zip(after) {
        assert!(before.abs_diff(after) < 40, "{before} {after}");
    }
}

/// The form in the browser may be older than what was changed on the screen since.
#[test]
fn an_old_form_does_not_become_a_new_one() {
    let mut desk = ready();
    let old = desk.station.desk().revision();
    let shows = |answer: &str, revision: u32| {
        let input = answer.split("id=\"revision\"").nth(1);
        input.is_some_and(|rest| {
            let tag = rest.split('>').next().unwrap();
            tag.contains(&format!("value=\"{revision}\""))
        })
    };
    let form = format!("revision={old}&language=1&spoken=1");
    assert!(shows(&body(&desk.ask("POST", "/draft", &form)), old));
    desk.station.desk().revise();
    let new = desk.station.desk().revision();
    assert_ne!(old, new);
    assert!(shows(&body(&desk.ask("POST", "/draft", &form)), old));
    let form = format!("revision={new}&language=1&spoken=1");
    assert!(shows(&body(&desk.ask("POST", "/draft", &form)), new));
}

/// The first line has to be the password. Another program in the network does not take the place of the first.
#[test]
fn the_stream_opens_for_the_password_only() {
    let mut desk = ready();
    desk.go(1000);
    let key = desk.station.desk().config.network.key.clone();
    let knock = |desk: &mut Whole, key: &str| {
        desk.world().visitor = true;
        desk.go(5);
        let content = format!("$W,{key}");
        let sum = cab_bridge_firmware::protocol::CRC.checksum(content.as_bytes());
        let line = format!("{content}|C,{sum:04X}\n");
        desk.world().stream.incoming.extend(line.bytes());
        desk.go(50);
    };
    knock(&mut desk, "abcdefghjkmn");
    assert!(!desk.world().stream.open);
    knock(&mut desk, &key);
    let sent: Vec<u8> = desk.world().stream.outgoing.drain(..).collect();
    let sent = String::from_utf8(sent).unwrap();
    assert!(sent.starts_with("$W,ok|") && sent.contains("$A,"), "{sent}");
    desk.world().visitor = true;
    desk.go(5);
    let refused = format!("{:?}", desk.world().stream_orders.last());
    assert!(refused.starts_with("Some(Refuse") && desk.world().stream.open);
}

fn named(desk: &mut Whole) -> bool {
    desk.world().radio.name.as_deref() == Some("cabbridge")
}

#[test]
fn the_desk_has_its_name_again_when_the_home_network_is_back() {
    let mut desk = ready();
    desk.station.desk().config.network.name = b"home".iter().copied().collect();
    desk.station.desk().save();
    desk.restart();
    for _ in 0..2 {
        desk.world().radio.on = true;
        desk.wait("its name", named);
        desk.world().radio.on = false;
        desk.wait("the loss", |desk| desk.world().radio.name.is_none());
    }
    // The router may give another address without a loss.
    desk.world().radio.on = true;
    desk.wait("its name", named);
    desk.world().radio.name = None;
    desk.go(100);
    assert!(!named(&mut desk));
    desk.world().radio.address = [192, 168, 0, 7].into();
    desk.wait("its name at the new address", named);
}

/// The phone that set it up is still in the network of the desk.
#[test]
fn the_desk_has_its_name_before_the_setup_is_closed() {
    let mut desk = ready();
    desk.wait("setup", |desk| desk.world().radio.setup);
    let name = b"home".iter().copied().collect();
    let password = desk.station.desk().config.network.password.clone();
    desk.station.desk().join_wifi(name, password);
    desk.go(1000);
    assert!(named(&mut desk) && desk.world().radio.setup);
}

/// The panel has no screen and no motors: buttons at the pins and potentiometers.
#[test]
fn a_button_panel_works_without_the_desk() {
    let mut panel = Whole::new(World::new(false));
    panel.go(100);
    assert_eq!(panel.station.desk().config.layout, Layout::Panel);
    assert!(panel.station.screen().is_none());
    panel.world().pins[2] = false;
    panel.world().pots[0] = 4095;
    panel.go(300);
    let state = panel.station.desk().state();
    assert!(state.frame.starts_with("$A,16383,") && state.frame.contains("|B,0000000000000001|"));
    assert_eq!(
        state.frame.split_once('|').unwrap().0.matches(',').count(),
        3
    );

    // Its calibration button, held for three seconds, follows the levers for five seconds.
    panel.world().pots[0] = 2000;
    panel.world().pins[17] = false;
    panel.go(3100);
    panel.world().pins[17] = true;
    assert!(panel.station.desk().sweeping());
    for pot in [1000, 3000, 2000] {
        panel.world().pots[0] = pot;
        panel.go(500);
    }
    panel.go(5000);
    let lever = *panel.station.desk().config.lever(0).unwrap();
    assert!(
        lever.low.unwrap().0.abs_diff(4000) < 40 && lever.high.unwrap().0.abs_diff(12_000) < 40
    );
}

/// No app holds the power back for a gamepad.
#[test]
fn a_gamepad_gets_no_power_after_a_restart_before_the_lever_was_at_zero() {
    let mut panel = Whole::new(World::new(false));
    panel.station.desk().config.gamepad = true;
    panel.station.desk().save();
    panel.world().pots[0] = 4095;
    panel.restart();
    for (pot, given) in [
        (4095, Position::MIN),
        (0, Position::MIN),
        (4095, Position::MAX),
    ] {
        panel.world().pots[0] = pot;
        panel.go(300);
        let report = panel.world().gamepad.unwrap();
        assert_eq!(report.axes[0], Some(given), "{pot}");
    }
}
