//! One function per scenario. Each starts its own desk, app and game, panics on a failure and returns what it measured.
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use cab_bridge::commands::{game as games, profile};
use cab_bridge::models::{AXIS_CENTER, AXIS_MAX, ControllerProfile, ControllerState, SIMRAIL};

use crate::app::App;
use cab_bridge_simulator::game::Game;

use crate::desk::{Desk, UsbPort, memory};
use crate::{sleep, wait};

pub type Scenario = fn() -> String;

pub const ALL: &[(&str, Scenario)] = &[
    ("long-run", long_run),
    ("vehicles", vehicles),
    ("another-game", another_game),
    ("damaged-frames", damaged_frames),
    ("sensor-failure", sensor_failure),
    ("drive", drive),
    ("screen", screen),
    ("auto-neutral", auto_neutral),
    ("feel-change", feel_change),
    ("cruise-stop", cruise_stop),
    ("lamp-supply", lamp_supply),
    ("buzzer", buzzer),
    ("twin", twin),
    ("custom-curve", custom_curve),
    ("power-lost", power_lost),
    ("silent-cable", silent_cable),
    ("port-closed", port_closed),
    ("wifi-drop", wifi_drop),
    ("wifi-password", wifi_password),
    ("game-start", game_start),
    ("game-restart", game_restart),
    ("game-hangs", game_hangs),
    ("cab-change", cab_change),
    ("emergency-brake", emergency_brake),
    ("start-buttons", start_buttons),
    ("stuck-button", stuck_button),
    ("pulse-and-disconnect", pulse_and_disconnect),
    ("module-failure", module_failure),
    ("brake-without-lever", brake_without_lever),
    ("motor-fault", motor_fault),
    ("motor-hot", motor_hot),
    ("supply-lost", supply_lost),
    ("desk-answers", desk_answers),
    ("restart-in-power", restart_in_power),
    ("press-in-a-gap", press_in_a_gap),
    ("knob-order", knob_order),
    ("press-in-a-long-gap", press_in_a_long_gap),
    ("press-in-a-long-stall", press_in_a_long_stall),
    ("nobody-reads", nobody_reads),
    ("frozen-app", frozen_app),
    ("calibrate-without-bus", calibrate_without_bus),
    ("emergency-in-a-gap", emergency_in_a_gap),
    ("button-panel", button_panel),
    ("checksum", checksum),
];

pub const HANDLE: &str = "physics_input_impuls/drive_handle";
pub const BRAKE: &str = "physics_input_impuls/main_brake";
const HORN: &str = "physics_input_impuls/horn";
pub const STOP: &str = "physics_input_impuls/emergency_brake_bt";
pub const CAB: &str = "physics_input_impuls/active_cab";
pub const LIGHTS: &str = "physics_input_impuls/light_pos";
pub const MAIN_SWITCH: &str = "physics_input_impuls/main_switch";

/// Power has to be off this long after the desk went silent: one second, and time for threads.
const SILENCE_MS: u64 = 1400;

pub struct World {
    pub game: Game,
    pub app: App,
    pub desk: Desk,
}

/// Everything runs and is connected over USB, the lever is at neutral.
pub fn world() -> World {
    let mut game = new_game();
    game.start();
    let app = App::new(game.port(), "impuls2-desk");
    let mut desk = Desk::new();
    desk.drive(0.0);
    desk.brake(0.0);
    desk.wait_levers(1);
    app.connect_usb(&desk);
    app.wait_game();
    game.expect(BRAKE, 0.0, 2000);
    game.expect(HANDLE, 0.0, 1000);
    // The game has this 0 from the start. The first reading of the drive lever can come some frames after the brake lever's.
    at_neutral(&mut desk, &app);
    // Most of them use the functions, the second page.
    desk.turn(1);
    World { game, app, desk }
}

/// The drive lever at neutral, so that it may give power.
pub fn at_neutral(desk: &mut Desk, app: &App) {
    desk.drive(0.0);
    // A lever that the desk holds says neutral before it is there.
    desk.settle(0);
    wait("lever at neutral", Duration::from_secs(5), || {
        let s = app.state();
        let lever = s.controller_state.axis(0);
        lever == Some(AXIS_CENTER) && !cab_bridge::mqtt::waits_for_zero(&s, &s.controller_state)
    });
}

/// Until a value of `/api/state` is this one.
fn state_has(desk: &mut Desk, name: &str, value: i64) {
    wait(name, Duration::from_secs(10), || {
        json(desk, "/api/state")[name] == value
    });
}

impl World {
    fn full_power(&mut self) {
        self.desk.drive(1.0);
        self.game.expect(HANDLE, 1.0, 1000);
    }

    /// Power stays off with the lever still pushed, and comes back after neutral.
    fn needs_neutral(&mut self) {
        self.desk.wait_levers(1);
        self.game.stays(HANDLE, 0.0, 700);
        at_neutral(&mut self.desk, &self.app);
        self.full_power();
    }

    fn done(mut self, notes: String) -> String {
        self.desk.check();
        notes
    }
}

fn drive() -> String {
    let mut w = world();
    // The start gave the game the levers and touched no switch.
    let topics = w
        .game
        .topics(Instant::now().checked_sub(Duration::from_secs(60)).unwrap());
    assert_eq!(topics, [HANDLE, BRAKE]);
    w.desk.drive(1.0);
    let lever = w.game.expect(HANDLE, 1.0, 1000);
    w.desk.drive(-1.0);
    w.game.expect(HANDLE, -1.0, 1000);
    w.desk.drive(0.0);
    w.game.expect(HANDLE, 0.0, 1000);
    w.game.stays(HANDLE, 0.0, 300);
    for (place, step) in [(1.0, 5.0), (0.6, 3.0), (0.0, 0.0)] {
        w.desk.brake(place);
        w.game.expect(BRAKE, step, 1000);
    }
    w.desk.press(8, true);
    let button = w.game.expect(HORN, 1.0, 500);
    w.desk.press(8, false);
    w.game.expect(HORN, 0.0, 500);
    w.desk.tell("lights 2");
    w.game.expect(LIGHTS, 2.0, 1000);
    w.desk.tell("gpio 6 0");
    w.game.expect(LIGHTS, 0.0, 1000);
    w.desk.tell("gpio 6 1");
    w.done(format!("lever to its end {lever:.0?}, button {button:.0?}"))
}

/// A game for a scenario. Each message the app sends it goes to the trace.
fn new_game() -> Game {
    let heard = |topic: &str, value| crate::trace::add(format!("game: {topic} {value}"));
    Game::new().heard_by(std::sync::Arc::new(heard))
}

pub fn shows(desk: &mut Desk, text: &str) {
    let start = Instant::now();
    loop {
        let screen = desk.screen();
        if screen.contains(text) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "no '{text}' on the screen: {screen}"
        );
        sleep(50);
    }
}

/// No sampling at neutral. Check the actual saved encoder counts, not a value from the dead zone.
fn auto_neutral() -> String {
    let mut desk = Desk::fresh();
    desk.wait_levers(4);
    for (angle, point) in [(-44.3, "low"), (44.3, "high")] {
        desk.angle(0, angle);
        desk.settle(0);
        let reply = desk.ask(
            "/point",
            &format!("lever=0&point={point}&source0=6&brake0=0&feel0=1"),
        );
        assert!(reply.starts_with("200"), "{reply}");
    }
    let reply = desk.ask("/api/config", "");
    let cfg: serde_json::Value = serde_json::from_str(reply.split_once(' ').unwrap().1).unwrap();
    let lever = &cfg["levers"][0];
    assert_eq!(lever["points"], 7, "{lever}");
    let midpoint = i64::midpoint(
        lever["low"].as_i64().unwrap(),
        lever["high"].as_i64().unwrap(),
    );
    assert_eq!(lever["neutral"], midpoint);
    // Boot waits for both levers. The train brake also uses two stops but must never acquire a centre.
    for (place, point) in [(0.0, "low"), (1.0, "high")] {
        desk.brake(place);
        desk.settle(1);
        let reply = desk.ask(
            "/point",
            &format!("lever=1&point={point}&source1=10&brake1=1&feel1=10"),
        );
        assert!(reply.starts_with("200"), "{reply}");
    }
    desk.lose_power();
    desk.power_on();
    let reply = desk.ask("/api/config", "");
    let cfg: serde_json::Value = serde_json::from_str(reply.split_once(' ').unwrap().1).unwrap();
    assert_eq!(cfg["levers"][0]["neutral"], midpoint);
    assert_eq!(cfg["levers"][1]["points"], 5);
    format!("neutral {midpoint} persisted after both stops")
}

/// Cab indications must not interrupt the vehicle menu. Lamps still follow the game.
fn screen() -> String {
    let mut w = world();
    w.game.report("physics_output_impuls/pipe_pressure", 5.0);
    w.game.report("physics_output_impuls/shp", 1.0);
    w.desk.turn(-1);
    shows(&mut w.desk, "36WEd Impuls 2");
    shows(&mut w.desk, "Ready to drive");
    w.desk.turn(1);
    shows(&mut w.desk, "Cab active");
    // The lamp in the acknowledge button is output 4 of the first lamp chip on the panel.
    wait("lit button", Duration::from_secs(2), || {
        w.desk.lamps().starts_with("1 0010")
    });
    let menu = w.desk.screen();
    assert!(
        menu.contains("Cab active") && !menu.contains("5.0 bar"),
        "{menu}"
    );
    assert!(!menu.starts_with("SHP"), "{menu}");
    w.game.report("physics_output_impuls/shp", 0.0);
    wait("dark button", Duration::from_secs(2), || {
        w.desk.lamps().starts_with("1 0000")
    });

    shows(&mut w.desk, "Cab active");
    w.desk.push();
    w.desk.turn(1);
    w.desk.push();
    w.game.expect(CAB, 1.0, 1000);
    shows(&mut w.desk, "On");

    // A long press must cancel both kinds of pending command without publishing either.
    let hold_menu = |desk: &mut Desk| {
        desk.tell("gpio 11 0");
        sleep(900);
        desk.tell("gpio 11 1");
        sleep(100);
    };
    let start = Instant::now();
    w.desk.turn(3);
    shows(&mut w.desk, ">Lower panto");
    w.desk.push();
    shows(&mut w.desk, "Confirm command");
    hold_menu(&mut w.desk);
    shows(&mut w.desk, ">Lower panto");
    w.desk.turn(3);
    w.desk.push();
    shows(&mut w.desk, "Choose a value");
    w.desk.turn(1);
    shows(&mut w.desk, "Front");
    hold_menu(&mut w.desk);
    shows(&mut w.desk, ">Pantographs");
    assert!(
        !w.game
            .topics(start)
            .iter()
            .any(|topic| topic.contains("pantograph_set"))
    );
    hold_menu(&mut w.desk);
    w.desk.turn(9);
    w.desk.push();
    w.desk.push();
    shows(&mut w.desk, "Close the game first");
    // Out of the list, then to the first page. A press there leads back to the functions.
    hold_menu(&mut w.desk);
    hold_menu(&mut w.desk);
    shows(&mut w.desk, "Ready to drive");
    w.desk.push();
    shows(&mut w.desk, ">Pantographs");

    // Without the game nothing old may stay on the screen or in the buttons.
    w.game.report("physics_output_impuls/shp", 1.0);
    wait("lit button", Duration::from_secs(2), || {
        w.desk.lamps().starts_with("1 0010")
    });
    w.game.stop();
    let dark = wait("dark button", Duration::from_secs(4), || {
        w.desk.lamps().starts_with("1 0000")
    });
    shows(&mut w.desk, "Waiting for SimRail");
    w.done(format!("lamps dark {dark:.1?} after the end of the game"))
}

fn config(desk: &mut Desk) -> serde_json::Value {
    json(desk, "/api/config")
}

/// The body of an answer of the web server.
fn json(desk: &mut Desk, path: &str) -> serde_json::Value {
    let reply = desk.ask(path, "");
    serde_json::from_str(reply.split_once(' ').unwrap().1).unwrap()
}

/// Exercise S4 with the real profile conversion, including the first half of the stroke.
fn cruise_stop() -> String {
    let dragon: ControllerProfile =
        serde_json::from_str(include_str!("../../../../profiles/dragon2-desk.json")).unwrap();
    let axis = dragon.axes.iter().find(|a| a.index == 2).unwrap();
    assert_eq!(axis.off_below, Some(0.0));
    let mut desk = Desk::new();
    desk.wait_levers(1);
    let form = format!(
        "lever=0&feel=4&strength=80&damping=40&revision={}",
        config(&mut desk)["revision"]
    );
    assert_eq!(desk.ask("/api/haptics", &form), "200 OK");
    assert_eq!(
        desk.ask("/api/calibrate", "lever=0&point=neutral"),
        "400 This lever does not use a manual neutral point."
    );
    assert_eq!(desk.ask("/api/calibrate", "lever=0&point=reset"), "200 OK");
    // Reset restores S1. Select S4 on the IPS before capturing either stop.
    desk.turn(9);
    desk.push();
    desk.turn(3);
    shows(&mut desk, ">Siła S1");
    desk.push();
    // The feels of a brake are left out.
    desk.turn(1);
    desk.push();
    shows(&mut desk, ">Siła S4");
    desk.turn(-3);
    desk.push();
    shows(&mut desk, "Ustaw OFF");
    desk.tell("gpio 11 0");
    sleep(900);
    desk.tell("gpio 11 1");
    sleep(120);
    for (angle, point) in [(-44.3, "low"), (44.3, "high")] {
        desk.angle(0, angle);
        desk.settle(0);
        assert_eq!(
            desk.ask("/api/calibrate", &format!("lever=0&point={point}")),
            "200 OK"
        );
    }
    let cfg = config(&mut desk);
    assert_eq!(cfg["levers"][0]["points"], 5);
    assert_eq!(cfg["levers"][0]["feel"], 4);
    for (angle, expected) in [(-43.9, -1.0), (-21.7, 30.0), (0.0, 60.0), (44.3, 120.0)] {
        desk.angle(0, angle);
        desk.settle(0);
        let reply = desk.ask("/api/state", "");
        let state: serde_json::Value =
            serde_json::from_str(reply.split_once(' ').unwrap().1).unwrap();
        let lever = &state["levers"][0];
        assert_eq!(lever["status"], 1);
        let value = lever["value"].as_f64().unwrap();
        if expected < 0.0 {
            assert_eq!(value, 0.0);
        }
        let actual = axis.output_value(value / 16383.0);
        assert!(
            (actual - expected).abs() < 0.3,
            "angle {angle}: {actual}, {lever}"
        );
    }
    "OFF, 30, 60 and 120 across the S4 stroke".into()
}

/// The API, the knob and the configurator must all follow the same calibration rules.
fn feel_change() -> String {
    let mut desk = Desk::new();
    desk.drive(0.0);
    desk.wait_levers(1);
    manual_feel_blocks_usb(&mut desk);
    neutral_at_an_end_is_refused(&mut desk);
    let centered = preset_recentres_neutral(&mut desk);
    moved_end_recentres_neutral(&mut desk, &centered);
    knob_and_page_restore_preset(&mut desk);
    "USB blocked without neutral, preset emergency and midpoint restored".into()
}

/// Changes the feel of lever 0 as the web page does, and returns the lever after the change.
fn change_feel(desk: &mut Desk, feel: u8) -> serde_json::Value {
    let form = format!(
        "lever=0&feel={feel}&strength=80&damping=40&revision={}",
        config(desk)["revision"]
    );
    assert_eq!(desk.ask("/api/haptics", &form), "200 OK");
    sleep(120);
    config(desk)["levers"][0].clone()
}

fn middle(l: &serde_json::Value) -> i64 {
    i64::midpoint(l["low"].as_i64().unwrap(), l["high"].as_i64().unwrap())
}

fn manual_feel_blocks_usb(desk: &mut Desk) {
    let manual = change_feel(desk, 7);
    assert_eq!(manual["points"], 5);
    assert_eq!(manual["emergency"], 0.0);
    desk.drive(1.0);
    sleep(300);
    let state = desk.ask("/api/state", "");
    let state: serde_json::Value = serde_json::from_str(state.split_once(' ').unwrap().1).unwrap();
    assert_eq!(state["levers"][0]["status"], 4);
    assert_eq!(state["levers"][0]["value"], 8192);
    // Verify the actual USB frames as well. The HTTP view substitutes 8192 for a missing axis.
    let mut port = desk.open_usb(Duration::from_millis(100));
    let mut data = [0; 4096];
    let mut frames = String::new();
    wait("drive axis withheld", Duration::from_secs(2), || {
        let n = port.read(&mut data).unwrap_or(0);
        frames.push_str(&String::from_utf8_lossy(&data[..n]));
        frames.matches("$A,-1,").count() >= 3
    });
    drop(port);
}

fn neutral_at_an_end_is_refused(desk: &mut Desk) {
    let before = config(desk);
    assert_eq!(
        desk.ask("/api/calibrate", "lever=0&point=neutral"),
        "400 Neutral is too close to an end stop."
    );
    let reply = desk.ask(
        "/point",
        "lever=0&point=neutral&source0=6&brake0=0&feel0=7&language=0",
    );
    assert!(
        reply.contains("Położenie neutralne jest zbyt blisko ogranicznika."),
        "{reply}"
    );
    assert_eq!(config(desk), before);
}

/// Returns the lever with the preset back.
fn preset_recentres_neutral(desk: &mut Desk) -> serde_json::Value {
    desk.drive(-0.7);
    desk.settle(0);
    assert_eq!(
        desk.ask("/api/calibrate", "lever=0&point=neutral"),
        "200 OK"
    );
    desk.wait_levers(1);
    let shifted = config(desk)["levers"][0]["neutral"].as_i64().unwrap();
    let centered = change_feel(desk, 1);
    assert_ne!(shifted, middle(&centered));
    assert_eq!(centered["neutral"], middle(&centered));
    assert_eq!(centered["emergency"], 14.5);
    assert!(
        desk.ask("/api/calibrate", "lever=0&point=neutral")
            .starts_with("400")
    );
    centered
}

fn moved_end_recentres_neutral(desk: &mut Desk, centered: &serde_json::Value) {
    // Move one end alone, within the accepted mechanical span.
    desk.angle(0, -40.0);
    desk.settle(0);
    assert_eq!(desk.ask("/api/calibrate", "lever=0&point=low"), "200 OK");
    let new = config(desk)["levers"][0].clone();
    assert_ne!(middle(&new), middle(centered));
    assert_eq!(new["neutral"], middle(&new));
}

fn knob_and_page_restore_preset(desk: &mut Desk) {
    desk.drive(0.0);
    desk.turn(9);
    desk.push();
    desk.turn(3);
    shows(desk, ">Siła S1");
    desk.push();
    desk.turn(2);
    desk.push();
    shows(desk, ">Siła S5");
    let manual = config(desk)["levers"][0].clone();
    assert_eq!(manual["points"], 5);
    assert_eq!(manual["emergency"], 0.0);
    let form = format!(
        "revision={}&layout=1&was=1&language=1&brightness=70&volume=50&direction=6&source0=6&zone0=7&feel0=1&emergency0=0&brake0=0&source1=10&brake1=1&feel1=10",
        config(desk)["revision"]
    );
    // The feel of a brake would push a drive lever the wrong way.
    let mirrored = desk.ask("/save", &form.replace("feel0=1&", "feel0=10&"));
    assert!(mirrored.contains("other type of lever"), "{mirrored}");
    for foreign in ["@foreign=1", "@host=evil.example"] {
        let reply = desk.ask("/save", &format!("{form}&{foreign}"));
        assert!(reply.starts_with("403"), "{reply}");
    }
    assert!(
        desk.ask("/api/config", "@host=evil.example")
            .starts_with("403")
    );
    let reply = desk.ask("/save", &form);
    assert!(reply.starts_with("200"), "{reply}");
    let saved = config(desk)["levers"][0].clone();
    assert_eq!(saved["neutral"], middle(&saved));
    assert_eq!(saved["emergency"], 14.5);
    assert_eq!(saved["points"], 7);
}

const CURVE: &str = "/api/curve";

fn curve_form(desk: &mut Desk, mode: &str) -> String {
    let rev = config(desk)["revision"].as_u64().unwrap();
    format!(
        "lever=0&base=1&mode={mode}&strength=60&damping=50&revision={rev}&points=-4444:97:97,-4290:-225:-225,-4235:-295:-295,-4202:-318:-318,-3927:-137:-137,-3828:-137:-137,-3795:-88:-88,-3784:-48:-48,-3762:-8:-8,-3718:8:8,-3663:128:128,-3553:137:137,-3322:291:291,-3300:274:274,-3179:28:28,-3146:0:0,-3091:-120:-120,-2990:-120:-120,-2860:0:0,-605:0:0,-572:48:48,-561:88:88,-539:128:128,-528:137:137,-385:137:137,-165:245:245,-88:171:191,88:-191:-171,165:-245:-245,385:-137:-137,528:-137:-137,539:-128:-128,561:-88:-88,572:-48:-48,605:0:0,4180:0:0,4444:-552:-552"
    )
}

fn custom_curve() -> String {
    let mut desk = Desk::new();
    desk.drive(0.0);
    desk.brake(0.0);
    desk.wait_levers(1);
    let link = desk.open_usb(Duration::from_millis(100));
    wait("desk with an app", Duration::from_secs(5), || {
        json(&mut desk, "/api/state")["app"] == true
    });
    let before = config(&mut desk);
    let trial = curve_form(&mut desk, "trial");
    bad_curves_are_refused(&mut desk, &trial);
    trial_times_out(&mut desk, &trial);
    applied_curve_can_be_stopped(&mut desk, &before);
    curve_starts_only_at_rest(&mut desk);
    new_feel_drops_curve(&mut desk);
    closed_link_drops_curve(&mut desk, link);
    drop(desk);
    game_locks_curve()
}

fn bad_curves_are_refused(desk: &mut Desk, trial: &str) {
    for bad in [
        "88:-191:-171,88:-191:-171",
        "88:0:0",
        "88:601:601",
        "88:-170:-192",
        "bad",
    ] {
        assert!(
            desk.ask(CURVE, &trial.replace("88:-191:-171", bad))
                .starts_with("400")
        );
    }
    assert!(
        desk.ask(CURVE, &trial.replace("-4202:-318:-318", "-4202:-310:-310"))
            .starts_with("400")
    );
}

fn trial_times_out(desk: &mut Desk, trial: &str) {
    let start = Instant::now();
    assert_eq!(desk.ask(CURVE, trial), "200 OK");
    state_has(desk, "trialMask", 1);
    assert!(desk.ask(CURVE, trial).starts_with("409"));
    state_has(desk, "customMask", 0);
    assert!(start.elapsed() > Duration::from_secs(4), "ended too early");
}

fn applied_curve_can_be_stopped(desk: &mut Desk, before: &serde_json::Value) {
    let apply = curve_form(desk, "apply");
    assert_eq!(desk.ask(CURVE, &apply), "200 OK");
    state_has(desk, "customMask", 1);
    assert_eq!(json(desk, "/api/state")["trialMask"], 0);
    assert_eq!(config(desk)["levers"], before["levers"]);
    assert_eq!(desk.ask(CURVE, "lever=0&mode=stop"), "200 OK");
    state_has(desk, "customMask", 0);
    assert!(desk.ask(CURVE, &apply).starts_with("409"));
}

fn curve_starts_only_at_rest(desk: &mut Desk) {
    desk.drive(1.0);
    desk.settle(0);
    let apply = curve_form(desk, "apply");
    assert!(
        desk.ask(CURVE, &apply).starts_with("409"),
        "must start at rest"
    );
    desk.drive(0.0);
    desk.settle(0);
    assert_eq!(desk.ask(CURVE, &apply), "200 OK");
    state_has(desk, "customMask", 1);
}

fn new_feel_drops_curve(desk: &mut Desk) {
    let rev = config(desk)["revision"].as_u64().unwrap();
    let reset = format!("lever=0&feel=1&strength=80&damping=10&revision={rev}");
    assert_eq!(desk.ask("/api/haptics", &reset), "200 OK");
    state_has(desk, "customMask", 0);
}

fn closed_link_drops_curve(desk: &mut Desk, link: UsbPort) {
    let apply = curve_form(desk, "apply");
    assert_eq!(desk.ask(CURVE, &apply), "200 OK");
    state_has(desk, "customMask", 1);
    drop(link);
    state_has(desk, "customMask", 0);
}

fn game_locks_curve() -> String {
    let mut w = world();
    let trial = curve_form(&mut w.desk, "trial");
    assert!(w.desk.ask(CURVE, &trial).starts_with("409"));
    w.done("custom force, stale writes, timeout, stop, disconnect and game lock".into())
}

/// Read back controller outputs and check the service and tuning interlocks.
fn twin() -> String {
    let mut desk = Desk::new();
    desk.drive(0.0);
    desk.brake(0.0);
    desk.wait_levers(1);
    let old = config(&mut desk);
    let form = format!(
        "lever=0&feel=5&strength=60&damping=40&revision={}",
        old["revision"]
    );
    bad_tuning_is_refused(&mut desk, &form);
    tuning_is_stored_once(&mut desk, &form);
    lamps_and_knob_are_read_back(&mut desk);
    drop(desk);
    game_locks_tuning();
    "tuning, calibration, lamp read-back and game interlocks".into()
}

fn bad_tuning_is_refused(desk: &mut Desk, form: &str) {
    for bad in ["strength=101", "strength=24", "strength=a", "strength=60x"] {
        assert!(
            desk.ask("/api/haptics", &form.replace("strength=60", bad))
                .starts_with("400")
        );
    }
    assert!(
        desk.ask("/api/haptics", &form.replace("feel=5", "feel=2"))
            .starts_with("400")
    );
}

fn tuning_is_stored_once(desk: &mut Desk, form: &str) {
    assert_eq!(desk.ask("/api/haptics", form), "200 OK");
    assert!(desk.ask("/api/haptics", form).starts_with("409"));
    let new = config(desk);
    assert_eq!(new["levers"][0]["strength"], 60);
    assert_eq!(new["levers"][0]["damping"], 40);
    assert_eq!(new["levers"][0]["feel"], 5);
    assert_eq!(new["levers"][0]["emergency"], 0.0);
    assert_eq!(new["levers"][0]["points"], 5);
    assert_eq!(new["levers"][0]["neutral"], 0);
}

fn lamps_and_knob_are_read_back(desk: &mut Desk) {
    assert_eq!(desk.ask("/api/test-lamps", "enabled=1"), "200 OK");
    wait("lamps of the test", Duration::from_secs(5), || {
        let state = json(desk, "/api/state");
        u64::from_str_radix(state["lights"].as_str().unwrap(), 16).unwrap() != 0
    });
    assert_eq!(desk.ask("/api/test-lamps", "enabled=0"), "200 OK");
    desk.turn(2);
    state_has(desk, "menuTurn", 2);
    let next = json(desk, "/api/state");
    assert_eq!(next["knobPush"], 0);
    assert!(next.get("vehicle").is_none());
}

fn game_locks_tuning() {
    let mut w = world();
    let form = format!(
        "lever=0&feel=0&strength=100&damping=0&revision={}",
        config(&mut w.desk)["revision"]
    );
    wait("vehicle rows", Duration::from_secs(4), || {
        let text = w.desk.ask("/api/state", "");
        let state: serde_json::Value =
            serde_json::from_str(text.split_once(' ').unwrap().1).unwrap();
        state["vehicle"]["rows"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty() && rows.len() <= 7)
    });
    assert!(w.desk.ask("/api/haptics", &form).starts_with("409"));
    assert!(
        w.desk
            .ask("/api/test-lamps", "enabled=1")
            .starts_with("409")
    );
}

/// The lamps have a brightness of their own, and a short in their supply is named only while several of them are lit.
fn lamp_supply() -> String {
    let mut w = world();
    w.desk.tell("short 1");
    sleep(1500);
    assert!(!w.desk.screen().contains("Short in the lamp supply"));
    assert_eq!(json(&mut w.desk, "/api/state")["lampShort"], false);
    // The page tests no lamps that a game uses.
    assert!(w.desk.ask("/lamps", "count=24").starts_with("400"));
    w.game.stop();
    wait("the lamp test", Duration::from_secs(10), || {
        w.desk.ask("/lamps", "count=24").starts_with("200")
    });
    w.game.start();
    w.app.wait_game();
    shows(&mut w.desk, "Short in the lamp supply");
    w.desk.tell("short 0");
    wait("end of the short", Duration::from_secs(10), || {
        json(&mut w.desk, "/api/state")["lampShort"] == false
    });

    w.desk.tell("gpio 11 0");
    sleep(60);
    w.desk.turn(-20);
    shows(&mut w.desk, "Screen brightness 5%");
    w.desk.tell("gpio 11 1");
    sleep(500);
    assert!(
        w.desk.lamps().starts_with('1'),
        "the lamps followed the screen"
    );

    // Settings are the last page. From the end of the list: restart, gamepad, Wi-Fi, glow, lamps.
    w.desk.turn(9);
    w.desk.push();
    w.desk.turn(40);
    // Wait for the end stop before reversing. Otherwise adjacent encoder
    // events may coalesce and leave the menu one row short.
    shows(&mut w.desk, ">Restart");
    w.desk.turn(-4);
    shows(&mut w.desk, ">Lamps bright");
    w.desk.push();
    shows(&mut w.desk, ">Lamps dim");
    wait("dim lamps", Duration::from_secs(2), || {
        w.desk.lamps().starts_with('2')
    });
    w.desk.push();
    wait("bright lamps", Duration::from_secs(2), || {
        w.desk.lamps().starts_with('1')
    });
    assert!(
        w.desk
            .ask("/api/config", "")
            .contains("\"brightness\":5,\"theme\":0,\"dimLamps\":0")
    );
    w.done(String::new())
}

/// The buzzer: SHP, the volume with a sample at every step, a song that SHP ends, and the fault of the 5 V supply.
fn buzzer() -> String {
    const SHP: &str = "physics_output_impuls/shp";
    let second = Duration::from_secs(1);
    let mut w = world();
    sleep(4000);
    assert_eq!(w.desk.buzzer().0, 0, "a healthy desk is silent");
    w.game.report(SHP, 1.0);
    wait("SHP sounds", 2 * second, || w.desk.buzzer().0 > 2600);
    let half = w.desk.buzzer().1;
    w.game.report(SHP, 0.0);
    wait("silence", 2 * second, || w.desk.buzzer().0 == 0);

    // From the end of the settings: restart, gamepad, Wi-Fi, glow, lamps, direction, two songs, volume.
    w.desk.turn(9);
    w.desk.push();
    w.desk.turn(40);
    // Wait for the end stop before reversing. Otherwise adjacent encoder
    // events may coalesce and leave the menu one row short.
    shows(&mut w.desk, ">Restart");
    w.desk.turn(-8);
    shows(&mut w.desk, ">Volume 50%");
    w.desk.push();
    w.desk.turn(5);
    wait("a sample", second, || w.desk.buzzer().0 > 0);
    shows(&mut w.desk, ">Volume 100%");
    w.game.report(SHP, 1.0);
    wait("louder", 2 * second, || w.desk.buzzer().1 > 3 * half);
    assert!((499..=500).contains(&w.desk.buzzer().1));
    w.desk.turn(-10);
    shows(&mut w.desk, ">Volume silent");
    wait("silent", second, || w.desk.buzzer().0 == 0);
    w.desk.turn(3);
    w.desk.push();
    assert!(w.desk.ask("/api/config", "").contains("\"volume\":30"));
    w.game.report(SHP, 0.0);
    wait("silence", 2 * second, || w.desk.buzzer().0 == 0);

    w.desk.turn(1);
    shows(&mut w.desk, ">Merry Christmas play");
    w.desk.push();
    shows(&mut w.desk, ">Merry Christmas stop");
    wait("the song", second, || w.desk.buzzer().0 > 1000);
    w.game.report(SHP, 1.0);
    shows(&mut w.desk, ">Merry Christmas play");
    w.game.report(SHP, 0.0);
    wait("silence", 2 * second, || w.desk.buzzer().0 == 0);

    // Keep SHP on while the fault passes the three-second threshold.
    w.game.report(SHP, 1.0);
    wait("SHP before fault", 2 * second, || w.desk.buzzer().0 > 2600);
    w.desk.tell("weak-five 1");
    sleep(5000);
    assert!(w.desk.buzzer().0 > 2600);
    w.game.report(SHP, 0.0);
    wait("deferred fault", 2 * second, || {
        (1400..=2100).contains(&w.desk.buzzer().0)
    });
    shows(&mut w.desk, "Fault of the 5 V supply");
    w.done(String::new())
}

/// The cable is pulled out in power with the horn on, and plugged in again.
fn power_lost() -> String {
    let mut w = world();
    w.full_power();
    w.desk.brake(0.6);
    w.game.expect(BRAKE, 3.0, 1000);
    w.desk.press(8, true);
    w.game.expect(HORN, 1.0, 500);
    w.desk.lose_power();
    let off = w.game.expect(HANDLE, 0.0, SILENCE_MS);
    w.game.expect(HORN, 0.0, 100);
    w.app.wait_lost(1500);
    w.desk.power_on();
    w.desk.drive(1.0);
    w.desk.brake(0.6);
    w.app.connect_usb(&w.desk);
    w.game.stays(BRAKE, 3.0, 100);
    w.needs_neutral();
    w.done(format!("power off after {off:.0?}"))
}

/// The desk goes silent without an error, as on a computer that hangs or a bad cable.
fn silent_cable() -> String {
    let mut w = world();
    w.full_power();
    w.desk.press(8, true);
    w.game.expect(HORN, 1.0, 500);
    w.app.cut.store(true, Ordering::Relaxed);
    let off = w.game.expect(HANDLE, 0.0, SILENCE_MS);
    w.game.expect(HORN, 0.0, 100);
    w.desk.press(8, false);
    sleep(500);
    w.app.cut.store(false, Ordering::Relaxed);
    w.needs_neutral();
    w.done(format!("power off after {off:.0?}"))
}

/// The port disappears under the app while the Pico goes on, and nobody reads for a while.
fn port_closed() -> String {
    let mut w = world();
    w.full_power();
    w.desk.forget_usb();
    w.desk.tell("usb 0");
    let off = w.game.expect(HANDLE, 0.0, SILENCE_MS);
    let lost = w.app.wait_lost(1500);
    sleep(1500);
    assert!(w.desk.ask("/api/state", "").contains("\"app\":false"));
    w.desk.tell("usb 1");
    w.app.connect_usb(&w.desk);
    w.needs_neutral();
    w.done(format!(
        "power off after {off:.0?}, end noticed {lost:.0?} later"
    ))
}

fn wifi_drop() -> String {
    let mut w = world();
    w.app.go_wireless(&w.desk);
    at_neutral(&mut w.desk, &w.app);
    w.full_power();
    w.desk.tell("wifi 0");
    let off = w.game.expect(HANDLE, 0.0, SILENCE_MS);
    let lost = w.app.wait_lost(4000);
    w.desk.tell("wifi 1");
    // The controller joins again by itself, at most every 15 seconds.
    let start = Instant::now();
    while w.app.state().serial_connected
        || !w
            .desk
            .ask("/api/state", "")
            .contains("\"wifi\":\"127.0.0.1\"")
    {
        assert!(start.elapsed() < Duration::from_secs(20), "no Wi-Fi");
        sleep(100);
    }
    let back = start.elapsed();
    w.app.connect_wifi(&w.desk);
    w.needs_neutral();
    // A short gap, after which the old connection goes on.
    w.desk.tell("wifi 0");
    w.game.expect(HANDLE, 0.0, SILENCE_MS);
    w.desk.tell("wifi 1");
    sleep(300);
    w.needs_neutral();
    w.done(format!(
        "power off after {off:.0?}, lost {lost:.1?} later, joined again after {back:.0?}"
    ))
}

/// The password of the desk: learned over the cable, wanted by port 7070 and by the web server.
fn wifi_password() -> String {
    use cab_bridge::error::BridgeError;
    let mut w = world();
    let key = w.app.learned();
    let refused = |r: cab_bridge::error::Result<_>| r.err().expect("refused");
    assert!(matches!(
        refused(App::knock(&w.desk, "abcdefghjkmn")),
        BridgeError::NeedsCable
    ));
    w.app.go_wireless(&w.desk);
    w.full_power();
    assert!(matches!(
        refused(App::knock(&w.desk, &key)),
        BridgeError::Busy
    ));
    w.game.stays(HANDLE, 1.0, 300);

    for path in [
        "/",
        "/live",
        "/api/config",
        "/api/state",
        "/wifi/key",
        "/save",
        "/boot",
    ] {
        assert!(w.desk.ask(path, "@home=1").starts_with("401"), "{path}");
        let wrong = w
            .desk
            .ask(path, "@home=1&@key=abcdefghjkmn&@login=cabbridge:x");
        assert!(wrong.starts_with("401") && !wrong.contains(&key), "{path}");
    }
    let ask = |w: &mut World, form: String| w.desk.ask("/api/config", &form);
    assert!(ask(&mut w, format!("@home=1&@key={key}")).starts_with("200"));
    assert!(ask(&mut w, format!("@home=1&@login=cabbridge:{key}")).starts_with("200"));
    assert!(
        ask(&mut w, String::new()).starts_with("200"),
        "over the cable"
    );

    // A new password ends the connection, and the old one is worth nothing.
    assert!(w.desk.ask("/wifi/key", "").starts_with("200"));
    w.app.wait_lost(4000);
    assert!(matches!(
        refused(App::knock(&w.desk, &key)),
        BridgeError::NeedsCable
    ));
    w.app.connect_usb(&w.desk);
    wait("new password", Duration::from_secs(5), || {
        w.app.learned() != key
    });
    at_neutral(&mut w.desk, &w.app);
    w.app.go_wireless(&w.desk);
    w.full_power();
    w.done(String::new())
}

/// The game starts with the lever in power, the emergency brake pressed or a switch on.
fn game_start() -> String {
    let mut w = world();
    w.game.stop();
    w.desk.drive(1.0);
    w.desk.press(8, true);
    wait("lever and horn", Duration::from_secs(5), || {
        let s = w.app.state();
        s.controller_state.axis(0) == Some(AXIS_MAX) && s.controller_state.is_button_pressed(8)
    });
    w.game.start();
    w.app.wait_game();
    w.game.expect(HANDLE, 0.0, 1000);
    assert_eq!(w.game.last(HORN), None, "a held button is not a press");
    shows(&mut w.desk, "Lever to 0 to drive");
    w.desk.press(8, false);
    w.needs_neutral();

    w.game.stop();
    w.desk.emergency();
    sleep(300);
    w.game.start();
    w.app.wait_game();
    w.game.expect(STOP, 1.0, 1000);
    w.game.expect(HANDLE, -1.0, 1000);

    // The controller is connected only once the game is already running.
    w.app.disconnect();
    w.game.stop();
    w.desk.drive(1.0);
    w.game.start();
    w.app.wait_game();
    w.app.connect_usb(&w.desk);
    w.game.expect(HANDLE, 0.0, 1000);
    w.needs_neutral();
    w.done(String::new())
}

/// Another session starts while the driver stays in power.
fn game_restart() -> String {
    let mut w = world();
    for _ in 0..2 {
        w.full_power();
        w.desk.press(8, true);
        w.game.expect(HORN, 1.0, 500);
        w.game.stop();
        w.desk.press(8, false);
        w.game.start();
        w.app.wait_game();
        // The horn of the last session is let go of, power never comes by itself.
        w.game.expect(HORN, 0.0, 1000);
        w.needs_neutral();
        assert!(
            !w.game
                .since(
                    Instant::now()
                        .checked_sub(Duration::from_millis(700))
                        .unwrap(),
                    HANDLE
                )
                .contains(&-1.0)
        );
    }
    w.done(String::new())
}

/// The game stops reading for a while. The last value it gets has to be the true one.
fn game_hangs() -> String {
    let mut w = world();
    w.full_power();
    w.game.hang(true);
    let start = Instant::now();
    let mut n = 0;
    while start.elapsed() < Duration::from_secs(20) {
        n += 1;
        w.desk.drive(if n % 2 == 0 { 1.0 } else { 0.3 });
        sleep(100);
    }
    w.desk.drive(0.0);
    sleep(300);
    w.game.hang(false);
    w.app.wait_game();
    w.game.expect(HANDLE, 0.0, 6000);
    w.game.stays(HANDLE, 0.0, 1500);
    w.full_power();
    w.done(String::new())
}

fn cab_change() -> String {
    let mut w = world();
    w.full_power();
    w.desk.brake(0.6);
    w.game.expect(BRAKE, 3.0, 1000);
    // Cab active is the second function.
    shows(&mut w.desk, "Cab active");
    w.desk.push();
    w.desk.turn(1);
    sleep(100);
    let start = Instant::now();
    w.desk.push();
    w.game.expect(CAB, 1.0, 1000);
    // With the next frame. Without one the lost link does it.
    w.game.expect(HANDLE, 0.0, SILENCE_MS);
    // The other cab hears of both levers, and gets no power.
    wait("levers for the other cab", Duration::from_secs(5), || {
        w.game.since(start, BRAKE) == [3.0] && w.game.since(start, HANDLE) == [0.0, 0.0]
    });
    // Once, and nothing else.
    sleep(500);
    assert_eq!(w.game.since(start, BRAKE), [3.0]);
    assert_eq!(w.game.since(start, HANDLE), [0.0, 0.0]);
    w.needs_neutral();
    w.done(String::new())
}

fn emergency_brake() -> String {
    let mut w = world();
    // Full service at its detent never presses it.
    w.desk.drive(-1.0);
    w.game.expect(HANDLE, -1.0, 1000);
    sleep(300);
    assert_ne!(w.game.last(STOP), Some(1.0));
    w.desk.emergency();
    let pressed = w.game.expect(STOP, 1.0, 500);
    w.game.stays(STOP, 1.0, 300);
    assert_eq!(w.game.last(HANDLE), Some(-1.0));

    // It stays without the desk, and with the lever still there afterwards.
    w.app.cut.store(true, Ordering::Relaxed);
    w.game.stays(STOP, 1.0, SILENCE_MS);
    w.app.cut.store(false, Ordering::Relaxed);
    w.game.stays(STOP, 1.0, 500);

    // A dead lever module does not release it either, and not the search for its zero afterwards.
    w.desk.tell("module 0 0");
    w.game.stays(STOP, 1.0, 2500);
    w.desk.tell("module 0 1");
    w.game.stays(STOP, 1.0, 1500);
    w.desk.wait_levers(1);
    w.game.stays(STOP, 1.0, 300);

    // Nor does a Pico that starts again: it looks for its levers first, and finds the brake lever before the drive lever.
    w.desk.brake(0.5);
    w.desk.tell("module 0 0");
    w.desk.forget_usb();
    w.desk.tell("restart");
    w.app.wait_lost(5000);
    // Not the position from before.
    w.app.state().controller_state = ControllerState::default();
    w.app.connect_usb(&w.desk);
    let start = Instant::now();
    while w.app.state().controller_state.axis(1).is_none() {
        assert!(start.elapsed() < Duration::from_secs(20), "no brake lever");
        sleep(20);
    }
    w.game.stays(STOP, 1.0, 1500);
    w.desk.tell("module 0 1");
    w.desk.wait_levers(1);
    w.game.stays(STOP, 1.0, 300);

    w.desk.drive(0.0);
    w.game.expect(STOP, -1.0, 1000);
    // The brake lets go before the lever is at neutral.
    at_neutral(&mut w.desk, &w.app);
    // From full power in one pull.
    w.full_power();
    w.desk.emergency();
    let pulled = w.game.expect(STOP, 1.0, 500);
    w.done(format!(
        "pressed after {pressed:.0?}, from full power {pulled:.0?}"
    ))
}

/// The first application must reach the broker even when the brake topic has no baseline.
fn brake_without_lever() -> String {
    let mut desk = Desk::new();
    desk.drive(0.0);
    desk.wait_levers(1);
    // Losing an already calibrated brake retains its last position. Start without one instead.
    assert_eq!(desk.ask("/api/calibrate", "lever=1&point=reset"), "200 OK");
    let mut game = new_game();
    game.start();
    let app = App::new(game.port(), "eu07-desk");
    app.connect_usb(&desk);
    app.wait_game();
    game.expect("physics_input_general/drive_handle", 0.0, 2000);
    let topic = "physics_input_general/main_brake";
    assert_eq!(game.last(topic), None);
    desk.emergency();
    game.expect(topic, 8.0, 1000);
    desk.drive(0.0);
    game.expect(topic, 2.0, 1000);
    desk.check();
    String::new()
}

fn sensor_failure() -> String {
    let mut w = world();
    let mut notes = String::new();
    for (name, dead, alive) in [
        ("ribbon cut", "ribbon 0 0", "ribbon 0 1"),
        ("no module", "module 0 0", "module 0 1"),
        ("bus hangs", "bus 0", "bus 1"),
    ] {
        w.full_power();
        w.desk.tell(dead);
        let start = Instant::now();
        while w.game.last(HANDLE) != Some(0.0) {
            assert!(
                start.elapsed() < Duration::from_millis(2500),
                "{name}: power stays on"
            );
            sleep(5);
        }
        let off = start.elapsed();
        write!(notes, "{name}: power off after {off:.1?}. ").unwrap();
        sleep(500);
        // The desk is still there: only the lever is gone.
        assert!(w.app.state().serial_connected);
        assert!(
            w.app.state().drive_held.is_empty(),
            "{name}: the desk went silent"
        );
        w.desk.tell(alive);
        w.needs_neutral();
        at_neutral(&mut w.desk, &w.app);
    }
    // A lever that looks for its zero moves by itself: nothing of that may reach the game.
    w.desk.tell("module 0 0");
    sleep(1500);
    w.desk.drive(1.0);
    w.desk.tell("module 0 1");
    w.game.stays(HANDLE, 0.0, 1500);
    w.desk.wait_levers(1);
    w.game.stays(HANDLE, 0.0, 300);
    at_neutral(&mut w.desk, &w.app);
    // A brake keeps its position.
    w.desk.brake(0.6);
    w.game.expect(BRAKE, 3.0, 1000);
    w.desk.tell("module 4 0");
    w.game.stays(BRAKE, 3.0, 2500);
    // The other lever is as good as before.
    w.full_power();
    w.done(notes)
}

/// A shorted motor takes the force away, but not the lever: it goes on, and the screen names it.
fn motor_fault() -> String {
    let mut w = world();
    w.full_power();
    w.desk.tell("motor 0 0");
    shows(&mut w.desk, "Drive: motor is shorted");
    assert_eq!(w.desk.force()[0], None);
    w.game.stays(HANDLE, 1.0, 1500);
    w.desk.drive(-1.0);
    w.game.expect(HANDLE, -1.0, 1000);
    // The saved settings stop core 1 for as long as the flash needs. No chip may notice.
    w.desk.brake(0.6);
    w.game.expect(BRAKE, 3.0, 1000);
    let answer = w
        .desk
        .ask("/api/lever", "lever=0&zone=7&emergency=14.5&brake=0");
    assert_eq!(answer, "200 OK");
    w.game.stays(BRAKE, 3.0, 1000);
    let state = w.desk.ask("/api/state", "");
    assert!(state.contains("\"motor\":3,\"fault\":0"), "{state}");
    w.done(String::new())
}

/// A motor that gets too hot loses its force and gets it back, and the lever works all the time.
fn motor_hot() -> String {
    let mut w = world();
    // Beside a detent the motor pushes with 43 mA for good. Only the first moment after the move has more.
    let pushes = |force: Option<u32>| force.is_some_and(|f| f > 30);
    let start = Duration::from_secs(20);
    w.desk.drive(0.5);
    wait("force", start, || pushes(w.desk.force()[0]));
    w.desk.tell("heat 0 1");
    wait("end of the force", Duration::from_secs(2), || {
        w.desk.force()[0].is_none_or(|f| f == 0)
    });
    w.full_power();
    let state = w.desk.ask("/api/state", "");
    assert!(
        !state.contains("\"motor\":3,\"fault\":0,\"temperature\":7"),
        "{state}"
    );
    w.desk.tell("heat 0 0");
    w.desk.drive(0.5);
    wait("force again", start, || pushes(w.desk.force()[0]));
    w.done(String::new())
}

/// The charger falls to 5 V in power: no motor may push, the game gets no power, and the brake stays.
fn supply_lost() -> String {
    let mut w = world();
    w.full_power();
    w.desk.brake(0.6);
    w.game.expect(BRAKE, 3.0, 1000);
    w.desk.tell("vbus 5000");
    let off = Instant::now();
    wait("motors off", Duration::from_secs(1), || {
        w.desk.force() == [None, None]
    });
    let off = off.elapsed();
    w.game.expect(HANDLE, 0.0, 2500);
    w.game.stays(BRAKE, 3.0, 1000);
    w.desk.tell("vbus 20000");
    w.needs_neutral();
    w.done(format!("motors off after {off:.0?}"))
}

/// The app takes what it does not find for the answer of an older desk. This firmware must say everything the app asks for.
fn desk_answers() -> String {
    use crate::controller::{Config, DESK_FIRMWARE, Live};
    let mut w = world();
    let config: Config = serde_json::from_value(config(&mut w.desk)).unwrap();
    assert!(config.is_desk() && config.version == DESK_FIRMWARE);
    assert!(config.revision.is_some() && config.gamepad.is_some() && !config.board.is_empty());
    let [drive, brake] = &config.levers[..2] else {
        panic!("two levers");
    };
    assert!(drive.is_module_drive() && brake.brake && !brake.is_module_drive());
    for lever in [drive, brake] {
        assert!(lever.points != 0 && lever.zone > 0.0 && lever.low != lever.high);
        assert!(lever.feel.is_some() && lever.strength.is_some() && lever.damping.is_some());
    }

    let said = json(&mut w.desk, "/api/state");
    let live: Live = serde_json::from_value(said.clone()).unwrap();
    assert!(live.revision == config.revision && live.is_supplied() && live.power_board);
    assert!(
        live.levers[..2]
            .iter()
            .all(crate::controller::Reading::is_driven)
    );
    // The names that the app knows are those that the desk sends.
    let known = serde_json::to_value(&live).unwrap();
    let missing = |known: &serde_json::Value, said: &serde_json::Value| -> Vec<String> {
        let names = known.as_object().unwrap().keys();
        names.filter(|n| said.get(n).is_none()).cloned().collect()
    };
    assert_eq!(missing(&known, &said), [""; 0]);
    assert_eq!(missing(&known["levers"][0], &said["levers"][0]), [""; 0]);
    w.done(String::new())
}

/// The cab button and the screen share one state, and the pantographs go up and down by turns.
fn start_buttons() -> String {
    const PANTO: &str = "physics_input_impuls/pantograph_set_rq";
    let mut w = world();
    for value in [2.0, 0.0, 2.0] {
        w.desk.press(37, true);
        w.game.expect(PANTO, value, 500);
        w.desk.press(37, false);
        w.game.expect(PANTO, 1.0, 500);
    }
    for value in [1.0, 0.0, 1.0] {
        // The second time from the screen.
        if value == 0.0 {
            select_cab(&mut w.desk);
            w.desk.push();
        } else {
            w.desk.press(38, true);
        }
        w.game.expect(CAB, value, 1000);
        w.desk.press(38, false);
        sleep(100);
    }
    w.done(String::new())
}

/// A module without power for a moment, and one that never comes back, while its buttons are held.
fn module_failure() -> String {
    let mut w = world();
    w.desk.press(36, true);
    w.game.expect(MAIN_SWITCH, 1.0, 500);
    w.desk.tell("module 4 0");
    let released = w.game.expect(MAIN_SWITCH, 0.0, 1500);
    w.desk.press(36, false);
    w.desk.tell("module 4 1");
    w.desk.wait_levers(1);
    w.desk.press(36, true);
    w.game.expect(MAIN_SWITCH, 1.0, 500);
    w.desk.tell("bus 0");
    let hung = w.game.expect(MAIN_SWITCH, 0.0, 1500);
    w.desk.press(36, false);
    w.desk.tell("bus 1");
    w.desk.wait_levers(1);
    at_neutral(&mut w.desk, &w.app);
    w.full_power();
    w.done(format!("buttons of a lost module released after {released:.0?}, with a hanging I2C bus after {hung:.0?}"))
}

fn stuck_button() -> String {
    let mut w = world();
    let sand = "physics_input_impuls/sanding_rq";
    let spring = "physics_input_impuls/springbrake_on";
    // Stuck for good: everything else goes on.
    w.desk.press(7, true);
    w.game.expect(sand, 1.0, 500);
    w.desk.press(60, true);
    w.game.expect(spring, 1.0, 500);
    w.full_power();
    w.desk.press(8, true);
    w.game.expect(HORN, 1.0, 500);
    w.desk.press(8, false);
    w.game.expect(HORN, 0.0, 500);

    // The spring brake turns on and off by turns: a stuck button must not press again after a gap.
    w.app.cut.store(true, Ordering::Relaxed);
    w.game.expect(sand, 0.0, SILENCE_MS);
    w.game.expect(spring, 0.0, 100);
    let gap = Instant::now();
    w.app.cut.store(false, Ordering::Relaxed);
    w.needs_neutral();
    assert!(
        w.game.since(gap, spring).is_empty(),
        "the stuck button pressed again"
    );
    w.game.stop();
    w.game.start();
    w.app.wait_game();
    sleep(700);
    // The spring brake was let go of just before, and the game may not have heard that. Neither is pressed again.
    assert_eq!(w.game.last(sand), None);
    assert!(matches!(w.game.last(spring), None | Some(0.0)));
    w.done(String::new())
}

/// A function of the screen is let go of after half a second, also when the desk is disconnected before that.
fn pulse_and_disconnect() -> String {
    let mut w = world();
    shows(&mut w.desk, "Cab active");
    w.desk.push();
    w.desk.turn(3);
    sleep(100);
    w.desk.push();
    w.game.expect(MAIN_SWITCH, 1.0, 500);
    w.game.expect(MAIN_SWITCH, 0.0, 700);
    w.desk.push();
    w.game.expect(MAIN_SWITCH, 1.0, 500);
    w.app.disconnect();
    w.game.expect(MAIN_SWITCH, 0.0, 1000);
    w.done(String::new())
}

/// The knob is pushed while Wi-Fi takes nothing for a moment. Frames may be skipped, a press may not.
fn press_in_a_gap() -> String {
    let mut w = world();
    w.app.go_wireless(&w.desk);
    shows(&mut w.desk, "Cab active");
    w.desk.push();
    w.desk.turn(1);
    w.desk.tell("wifi 0");
    sleep(200);
    w.desk.push();
    sleep(300);
    w.desk.tell("wifi 1");
    w.game.expect(CAB, 1.0, 1000);
    // Once, not again with the next line.
    sleep(300);
    assert_eq!(
        w.game.since(
            Instant::now().checked_sub(Duration::from_secs(5)).unwrap(),
            CAB
        ),
        [1.0]
    );
    w.done(String::new())
}

/// The knob is on "Cab active". The screen leaves its list when it hears of no functions for three seconds.
pub fn select_cab(desk: &mut Desk) {
    shows(desk, "Cab active");
    if !desk.screen().contains('>') {
        desk.push();
    }
    shows(desk, ">");
    // Send a single movement from the visible selection. Opposite turns made
    // before core 0 drains the encoder queue can be summed into one event.
    // In particular, -32 then +1 used to leave the cursor on the first row.
    let screen = desk.screen();
    let row = |needle: &str| {
        let at = screen
            .split('|')
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("missing {needle} on {screen}"));
        i32::try_from(at).unwrap()
    };
    let steps = row("Cab active") - row(">");
    if steps != 0 {
        desk.turn(steps);
    }
    shows(desk, ">Cab active");
}

/// Like a short gap, but longer than the second after which the link counts as lost: the press is too old now.
fn press_in_a_long_gap() -> String {
    let mut w = world();
    w.app.go_wireless(&w.desk);
    // At once, when the network library still takes it, and later, when it waits in the firmware.
    for wait_ms in [0, 200] {
        select_cab(&mut w.desk);
        w.desk.tell("wifi 0");
        sleep(wait_ms);
        w.desk.push();
        sleep(2000 - wait_ms);
        w.desk.tell("wifi 1");
        sleep(1000);
        assert!(w.app.state().serial_connected);
        assert_eq!(w.game.last(CAB), None, "pressed {wait_ms} ms into the gap");
    }
    // The next one counts again.
    select_cab(&mut w.desk);
    w.desk.push();
    w.game.expect(CAB, 1.0, 1000);
    w.done(String::new())
}

/// Core 0 waits three seconds in the Wi-Fi library. A press is too old then, and one after an old turn would mean
/// another function than the screen showed.
fn press_in_a_long_stall() -> String {
    let mut w = world();
    select_cab(&mut w.desk);
    let start = Instant::now();
    w.desk.tell("stall 2500");
    sleep(100);
    w.desk.push();
    sleep(3000);
    assert!(
        !w.game.topics(start).contains(&CAB.to_owned()),
        "an old press"
    );
    select_cab(&mut w.desk);
    w.desk.tell("stall 2500");
    sleep(100);
    w.desk.turn(1);
    sleep(1800);
    w.desk.push();
    sleep(1500);
    let topics = w.game.topics(start);
    assert!(
        topics.iter().all(|t| t == HANDLE || t == BRAKE),
        "{topics:?}"
    );
    select_cab(&mut w.desk);
    w.desk.push();
    w.game.expect(CAB, 1.0, 1000);
    w.done(String::new())
}

/// A program keeps the USB port open and stops reading. The firmware alone has to forget a press.
fn nobody_reads() -> String {
    let mut desk = Desk::new();
    let mut port = desk.open_usb(Duration::from_millis(50));
    let function = cab_bridge::serial::protocol::with_checksum("$M,0,p,0,?,Test");
    // The screen forgets a function after three seconds.
    let pause = |port: &mut UsbPort, ms: u64| {
        for _ in 0..ms / 250 {
            port.write_all(function.as_bytes()).unwrap();
            sleep(250);
        }
    };
    // Reading lasts at least half a second, and longer until there are `least` presses: a busy computer is slow.
    let events = |port: &mut UsbPort, least: usize| {
        let (mut all, mut buf, start) = (Vec::new(), [0; 4096], Instant::now());
        loop {
            let n = port.read(&mut buf).unwrap_or(0);
            all.extend_from_slice(&buf[..n]);
            let count = String::from_utf8_lossy(&all).matches("$E,0,P").count();
            let passed = start.elapsed().as_millis();
            if passed >= 500 && (count >= least || passed >= 5000) {
                return count;
            }
        }
    };
    pause(&mut port, 500);
    events(&mut port, 0);
    desk.turn(1);
    shows(&mut desk, "Test");
    desk.push();
    // All buffers are full after this.
    pause(&mut port, 3000);
    desk.push();
    pause(&mut port, 2000);
    let old = events(&mut port, 0);
    pause(&mut port, 250);
    desk.push();
    let new = events(&mut port, 1);
    assert_eq!((old, new), (0, 1), "old and new presses");
    desk.check();
    String::new()
}

/// The app hangs for three seconds. What was done on the desk meanwhile is not done later.
fn frozen_app() -> String {
    for wifi in [false, true] {
        let mut w = world();
        if wifi {
            w.app.go_wireless(&w.desk);
        }
        select_cab(&mut w.desk);
        w.full_power();
        let start = Instant::now();
        w.app.frozen.store(true, Ordering::Relaxed);
        for _ in 0..2 {
            w.desk.push();
            w.desk.press(36, true);
            sleep(100);
            w.desk.press(36, false);
            sleep(1200);
        }
        w.app.frozen.store(false, Ordering::Relaxed);
        w.game.expect(HANDLE, 0.0, 1000);
        w.needs_neutral();
        let topics = w.game.topics(start);
        assert_eq!(topics, [HANDLE], "Wi-Fi: {wifi}");
        select_cab(&mut w.desk);
        w.desk.push();
        w.game.expect(CAB, 1.0, 1000);
        w.desk.press(36, true);
        w.game.expect(MAIN_SWITCH, 1.0, 1000);
        w.done(String::new());
    }
    String::new()
}

/// The app hangs while the driver pulls the emergency brake and lets go of it, with the horn on.
fn emergency_in_a_gap() -> String {
    let mut w = world();
    w.app.go_wireless(&w.desk);
    w.full_power();
    let start = Instant::now();
    w.app.frozen.store(true, Ordering::Relaxed);
    sleep(300);
    w.desk.press(8, true);
    w.desk.emergency();
    sleep(500);
    w.desk.drive(1.0);
    w.desk.press(8, false);
    sleep(1500);
    w.app.frozen.store(false, Ordering::Relaxed);
    let pressed = w.game.expect(STOP, 1.0, 1000);
    w.game.stays(STOP, 1.0, 300);
    let released = w.game.expect(STOP, -1.0, 1000);
    assert_eq!(w.game.since(start, STOP), [1.0, -1.0]);
    assert!(
        w.game.since(start, HORN).is_empty(),
        "only the brake is done late"
    );
    w.needs_neutral();
    w.done(format!(
        "pressed {pressed:.0?} after the app went on, released {released:.0?} after that check"
    ))
}

/// A lever is set up while the bus of the supply chip hangs, which takes the power from its module: the position from before must not become an end of the travel.
fn calibrate_without_bus() -> String {
    let mut desk = Desk::fresh();
    desk.wait_levers(4);
    desk.tell("bus 0");
    sleep(1500);
    desk.emergency();
    let answer = desk.ask("/api/calibrate", "lever=0&point=low");
    assert!(answer.starts_with("400"), "{answer}");
    desk.tell("bus 1");
    desk.wait_levers(4);
    let answer = desk.ask("/api/calibrate", "lever=0&point=low");
    assert_eq!(answer, "200 OK");
    // The encoder mark is at +10 degrees, with 16000 counts per turn of the lever.
    let expected = 8192 + ((crate::desk::FIRST_END - 10.0) * 16000.0 / 360.0).round() as i32;
    let config = desk.ask("/api/config", "");
    let low = (expected - 2..=expected + 2).any(|raw| config.contains(&format!("\"low\":{raw},")));
    assert!(low, "{config}");
    desk.check();
    String::new()
}

/// Pushed and then turned while core 0 is busy: the function that was selected acts, not the next one.
fn knob_order() -> String {
    let mut w = world();
    shows(&mut w.desk, "Cab active");
    w.desk.push();
    w.desk.turn(1);
    shows(&mut w.desk, ">Cab active");
    w.desk.tell("stall 900");
    sleep(100);
    w.desk.push();
    w.desk.turn(1);
    w.game.expect(CAB, 1.0, 2000);
    shows(&mut w.desk, ">Raise panto");
    let topics = w
        .game
        .topics(Instant::now().checked_sub(Duration::from_secs(60)).unwrap());
    assert!(!topics.iter().any(|t| t.ends_with("/pantograph_set_rq")));
    w.done(String::new())
}

/// The Pico restarts by itself while the lever is in power.
fn restart_in_power() -> String {
    let mut w = world();
    w.full_power();
    w.desk.forget_usb();
    // The form of the web page.
    let config = w.desk.ask("/api/config", "");
    let config: serde_json::Value =
        serde_json::from_str(config.split_once(' ').unwrap().1).unwrap();
    let mut form = format!(
        "revision={}&layout=1&was=1&language=1&brightness=70&dimLamps=1&direction={}",
        config["revision"], config["direction"]
    );
    for (i, lever) in config["levers"].as_array().unwrap().iter().enumerate() {
        let brake = &lever["brake"];
        write!(
            form,
            "&source{i}={}&zone{i}={}&emergency{i}={}&brake{i}={brake}",
            lever["source"], lever["zone"], lever["emergency"]
        )
        .unwrap();
    }
    // Saving restarts the desk, so it is refused while the game runs.
    assert!(w.desk.ask("/save", &form).starts_with("400"));
    w.game.stays(HANDLE, 1.0, 500);
    w.desk.ask("/boot", "");
    let off = w.game.expect(HANDLE, 0.0, 2500);
    w.app.wait_lost(2000);
    w.app.connect_usb(&w.desk);
    w.needs_neutral();
    w.done(format!("power off after {off:.0?}"))
}

/// The panel without a desk: potentiometers and buttons on the Pico itself, no screen, and one more button module.
fn button_panel() -> String {
    const PINS: [u8; 16] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 16, 18, 19];
    const PANTO: &str = "physics_input_impuls/pantograph_set_rq";
    let button = |desk: &mut Desk, bit: usize, on: bool| {
        desk.tell(&format!("gpio {} {}", PINS[bit], u8::from(!on)));
    };
    let mut game = new_game();
    game.start();
    let app = App::new(game.port(), "impuls2");
    let mut desk = Desk::panel();
    // It works without calibration, and with the lever in power it gives none at the start.
    desk.tell("pot 0 4095");
    app.connect_usb(&desk);
    app.wait_game();
    game.expect(HANDLE, 0.0, 2000);
    game.stays(HANDLE, 0.0, 500);
    desk.tell("pot 0 0");
    game.expect(HANDLE, -1.0, 1000);
    desk.tell("pot 0 4095");
    game.expect(HANDLE, 1.0, 1000);

    // Every button by its bit in the protocol, 16 and 29 are the ends of the module.
    for (bit, topic, on, off) in [
        (0, "physics_input_impuls/security_system_button", 1.0, 0.0),
        (3, HORN, 1.0, 0.0),
        (4, HORN, 2.0, 0.0),
        (6, STOP, 1.0, -1.0),
        (7, PANTO, 2.0, 1.0),
        (8, PANTO, 0.0, 1.0),
        (13, "physics_input_impuls/wiper", 2.0, 0.0),
    ] {
        button(&mut desk, bit, true);
        game.expect(topic, on, 500);
        button(&mut desk, bit, false);
        game.expect(topic, off, 500);
    }
    let pressed = |app: &App| app.state().controller_state.buttons;
    desk.tell("panel 0 1");
    wait("module button", Duration::from_secs(2), || {
        pressed(&app) == 1 << 16
    });
    desk.tell("buttons 0");
    wait("release", Duration::from_secs(2), || pressed(&app) == 0);

    // The key switch changes the cab: no power until the lever was at zero.
    button(&mut desk, 15, true);
    game.expect(CAB, 1.0, 500);
    game.expect(HANDLE, 0.0, 200);
    game.stays(HANDLE, 0.0, 1300);

    // Its button calibrates a lever that does not reach the ends of its potentiometer.
    desk.tell("pot 0 2000");
    desk.tell("gpio 17 0");
    wait("calibration", Duration::from_secs(10), || {
        desk.ask("/api/state", "").contains("\"sweeping\":true")
    });
    desk.tell("gpio 17 1");
    for place in [500, 3500, 500, 2000] {
        desk.tell(&format!("pot 0 {place}"));
        sleep(500);
    }
    wait("end of the calibration", Duration::from_secs(8), || {
        desk.ask("/api/state", "").contains("\"sweeping\":false")
    });
    for (place, value) in [(500, -1.0), (3500, 1.0)] {
        desk.tell(&format!("pot 0 {place}"));
        game.expect(HANDLE, value, 1000);
    }

    // Lost and back with the lever in power. The calibration is kept.
    button(&mut desk, 3, true);
    game.expect(HORN, 1.0, 500);
    desk.lose_power();
    let off = game.expect(HANDLE, 0.0, SILENCE_MS);
    game.expect(HORN, 0.0, 100);
    app.wait_lost(1500);
    desk.power_on();
    desk.tell("pot 0 3500");
    app.connect_usb(&desk);
    game.stays(HANDLE, 0.0, 700);
    for (place, value) in [(500, -1.0), (3500, 1.0)] {
        desk.tell(&format!("pot 0 {place}"));
        game.expect(HANDLE, value, 1000);
    }
    desk.check();
    format!("power off after {off:.0?}")
}

/// Damaged frames without a desk, many more than a cable brings.
fn checksum() -> String {
    let count = std::env::var("VIRTUAL_DESK_DAMAGES")
        .ok()
        .and_then(|n| n.parse().ok());
    let count = count.unwrap_or(250_000);
    let wrong = crate::damage::accepted(count);
    let notes = format!("wrong frames taken, of {count} each: {wrong:?}");
    // One in 65536 of those that still look like a frame.
    assert!(
        wrong.iter().all(|(_, n)| *n <= 3 + count / 30_000),
        "{notes}"
    );
    notes
}

/// Lost, changed and random bytes on the way: the game never gets a value the desk did not send.
fn damaged_frames() -> String {
    let mut w = world();
    w.desk.brake(0.6);
    w.game.expect(BRAKE, 3.0, 1000);
    w.desk.drive(-0.5);
    w.desk.settle(0);
    let start = Instant::now();
    let braking = w.game.last(HANDLE).unwrap();
    // Every read, then every third.
    for rate in [1, 3] {
        w.app.damage.store(rate, Ordering::Relaxed);
        sleep(10_000);
    }
    w.app.damage.store(0, Ordering::Relaxed);
    let topics = w.game.topics(start);
    let got: Vec<_> = topics.iter().map(|t| (t, w.game.since(start, t))).collect();
    let silent = |v: f32| (v - braking).abs() < 0.005;
    let fine = got
        .iter()
        .all(|(t, v)| t.as_str() == HANDLE && v.iter().all(|v| silent(*v)));
    assert!(fine, "the game got {got:?}");
    at_neutral(&mut w.desk, &w.app);
    w.full_power();
    w.done(String::new())
}

/// A game that the program was not written for: two files, with names of its own for everything. It tells itself which cab the
/// driver is in.
fn another_game() -> String {
    const SESSION: &str = "invented/session";
    let mut w = world();
    let folder = w.app.settings.join("profiles");
    std::fs::create_dir_all(folder.join("games")).unwrap();
    let port = w.game.port();
    // A file of the user counts more than the bundled one: here SimRail does not have its own port either.
    for game in [
        serde_json::json!({"id": "invented", "name": "Invented", "port": port, "cabTopic": SESSION, "typedValues": true}),
        serde_json::json!({"id": "simrail", "name": "SimRail", "port": port}),
    ] {
        let file = format!("games/{}.json", game["id"].as_str().unwrap());
        std::fs::write(folder.join(file), game.to_string()).unwrap();
    }
    let from = cab_bridge::profile::profiles_dir().join("impuls2-desk.json");
    let mut vehicle = serde_json::from_str(&std::fs::read_to_string(from).unwrap()).unwrap();
    rename_topics(&mut vehicle, &mut HashMap::new());
    (vehicle["game"], vehicle["name"]) = ("invented".into(), "invented-desk".into());
    std::fs::write(folder.join("invented.json"), vehicle.to_string()).unwrap();
    let vehicle: ControllerProfile = serde_json::from_value(vehicle).unwrap();
    let handle = vehicle.axes[0].mqtt_topic.clone();
    let stop = vehicle.buttons.iter().find(|b| b.index == 9).unwrap();

    w.full_power();
    let bridge = &w.app.bridge;
    assert!(games::set_game("invented", bridge).unwrap().is_none());
    // The old game lost its power, and its vehicles do not fit any more.
    w.game.expect(HANDLE, 0.0, 1000);
    let mine: Vec<_> = profile::list_profiles(bridge)
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(mine, ["invented-desk"]);
    assert!(profile::set_active_profile("impuls2-desk", bridge).is_err());
    w.game.report(SESSION, 1.0);
    w.app.choose("invented-desk");
    w.app.wait_game();
    w.game.expect(&handle, 0.0, 2000);
    w.game.stays(&handle, 0.0, 1500);
    at_neutral(&mut w.desk, &w.app);
    w.desk.drive(1.0);
    w.game.expect(&handle, 1.0, 1000);
    // Another cab, changed with the keyboard: only the game knows.
    w.game.report(SESSION, 2.0);
    w.game.expect(&handle, 0.0, 1000);
    w.game.stays(&handle, 0.0, 1500);
    w.desk.emergency();
    w.game.expect(&stop.mqtt_topic, stop.value_on as f32, 1000);
    at_neutral(&mut w.desk, &w.app);
    w.desk.drive(1.0);
    w.game.expect(&handle, 1.0, 1000);
    // Back again, with the vehicle of the last time.
    let back = games::set_game("simrail", bridge).unwrap();
    assert_eq!(back.unwrap().name, "impuls2-desk");
    w.game.expect(&handle, 0.0, 1000);
    w.app.wait_game();
    w.game.stays(HANDLE, 0.0, 500);
    // Each game got its values as it reads them.
    let typed = [&handle, HANDLE].map(|t| w.game.typed(t));
    assert_eq!(typed, [Some(true), Some(false)]);
    w.desk.check();
    String::new()
}

/// Gives every topic a name that says nothing.
fn rename_topics(value: &mut serde_json::Value, names: &mut HashMap<String, String>) {
    use serde_json::Value;
    if let Value::Array(all) = value {
        for v in all {
            rename_topics(v, names);
        }
        return;
    }
    let Value::Object(fields) = value else { return };
    for (key, inside) in fields {
        if !["mqttTopic", "stateTopic", "offTopic", "also"].contains(&key.as_str()) {
            rename_topics(inside, names);
            continue;
        }
        let topics = if let Value::Array(all) = inside {
            all.as_mut_slice()
        } else {
            std::slice::from_mut(inside)
        };
        for topic in topics {
            let next = format!("invented/{}", names.len());
            let old = topic.as_str().unwrap().to_owned();
            *topic = names.entry(old).or_insert(next).clone().into();
        }
    }
}

/// Every bundled desk profile: a start in power, neutral, power, emergency brake, lost link.
fn vehicles() -> String {
    let mut w = world();
    // The first vehicle may use the same topic: the game has this power before the choice.
    w.full_power();
    let World {
        game,
        app,
        mut desk,
    } = w;
    let mut count = 0;
    for entry in std::fs::read_dir(cab_bridge::profile::profiles_dir()).unwrap() {
        // The games are in a folder among them.
        let Ok(text) = std::fs::read_to_string(entry.unwrap().path()) else {
            continue;
        };
        let Ok(profile) = serde_json::from_str::<ControllerProfile>(&text) else {
            continue;
        };
        if !profile.name.ends_with("-desk") || profile.game != SIMRAIL {
            continue;
        }
        count += 1;
        let name = &profile.name;
        let axis = &profile.axes[0];
        let off = axis.power_off().unwrap() as f32;
        let full = axis.output_value(1.0) as f32;
        let stop = profile.buttons.iter().find(|b| b.index == 9).unwrap();
        desk.drive(1.0);
        desk.settle(0);
        let start = Instant::now();
        app.choose(name);
        app.wait_game();
        game.expect(&axis.mqtt_topic, off, 2000);
        game.stays(&axis.mqtt_topic, off, 500);
        let sent = game.since(start, &axis.mqtt_topic);
        assert!(!sent.iter().any(|v| axis.has_power(*v)), "{name}: {sent:?}");
        at_neutral(&mut desk, &app);
        desk.drive(1.0);
        game.expect(&axis.mqtt_topic, full, 1000);
        desk.emergency();
        game.expect(&stop.mqtt_topic, stop.value_on as f32, 1000);
        desk.drive(1.0);
        game.expect(&axis.mqtt_topic, full, 1000);
        app.cut.store(true, Ordering::Relaxed);
        let start = Instant::now();
        while game.last(&axis.mqtt_topic) != Some(off) {
            assert!(
                start.elapsed() < Duration::from_millis(SILENCE_MS),
                "{name}: power stays on"
            );
            sleep(5);
        }
        app.cut.store(false, Ordering::Relaxed);
    }
    desk.check();
    format!("{count} vehicles")
}

/// A driver who never rests, across the wrap of the 32-bit clock. `VIRTUAL_DESK_MINUTES` makes it longer.
fn long_run() -> String {
    let minutes = std::env::var("VIRTUAL_DESK_MINUTES")
        .ok()
        .and_then(|m| m.parse().ok());
    let length = Duration::from_secs_f64(minutes.unwrap_or(0.7) * 60.0);
    let mut w = world();
    // The desk starts 15 s before its clock wraps after 49.7 days.
    w.app.disconnect();
    w.desk = Desk::with_clock(u32::MAX - 15_000);
    w.desk.drive(0.0);
    w.desk.wait_levers(1);
    w.app.connect_usb(&w.desk);
    sleep(2000);
    let before = (w.desk.memory(), memory(std::process::id()));
    let (start, mut round) = (Instant::now(), 0u32);
    while start.elapsed() < length {
        round += 1;
        w.game.report(
            "physics_output_impuls/pipe_pressure",
            (round % 50) as f32 / 10.0,
        );
        w.game
            .report("physics_output_impuls/shp", (round % 2) as f32);
        w.full_power();
        w.desk.press(8, true);
        w.game.expect(HORN, 1.0, 500);
        w.desk.press(8, false);
        w.game.expect(HORN, 0.0, 500);
        w.desk.drive(-1.0);
        w.game.expect(HANDLE, -1.0, 1000);
        w.desk.brake(f64::from(round % 6) / 5.0);
        w.game.expect(BRAKE, (round % 6) as f32, 1000);
        w.desk.drive(0.0);
        w.game.expect(HANDLE, 0.0, 1000);
        w.desk.turn(if round % 2 == 0 { 1 } else { -1 });
        let lit = if round % 2 == 0 { "1 0000" } else { "1 0010" };
        wait("lamp", Duration::from_secs(2), || {
            w.desk.lamps().starts_with(lit)
        });
    }
    let after = (w.desk.memory(), memory(std::process::id()));
    w.done(format!(
        "{round} rounds, memory of the firmware process {} -> {} KB, of app and test {} -> {} KB",
        before.0, after.0, before.1, after.1
    ))
}
