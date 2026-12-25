//! One function per scenario. Each starts its own desk, app and game, panics on a failure and returns what it measured.
use std::io::{Read, Write};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use dragon_bridge::models::ControllerProfile;

use crate::app::App;
use crate::desk::{Desk, memory};
use crate::game::Game;
use crate::{sleep, wait};

pub type Scenario = fn() -> String;

pub const ALL: &[(&str, Scenario)] = &[
    ("long-run", long_run),
    ("vehicles", vehicles),
    ("damaged-frames", damaged_frames),
    ("sensor-failure", sensor_failure),
    ("drive", drive),
    ("screen", screen),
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
    ("stuck-button", stuck_button),
    ("pulse-and-disconnect", pulse_and_disconnect),
    ("module-failure", module_failure),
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
    ("haptic-lever", haptic_lever),
    ("haptic-dead", haptic_dead),
    ("haptic-hangs", haptic_hangs),
    ("haptic-supply", haptic_supply),
    ("haptic-power-silent", haptic_power_silent),
    ("haptic-weak-charger", haptic_weak_charger),
    ("haptic-version", haptic_version),
    ("haptic-data-pulled", haptic_data_pulled),
    ("haptic-setup", haptic_setup),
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
    let mut game = Game::new();
    game.start();
    let app = App::new(game.port, "impuls2-desk");
    let mut desk = Desk::new();
    desk.drive(0.0);
    desk.brake(0.0);
    app.connect_usb(&desk);
    app.wait_game();
    // The sensors are asked for the first time a second after the start.
    game.expect(BRAKE, 0.0, 2000);
    game.expect(HANDLE, 0.0, 1000);
    // The game has this 0 from the start. The first reading of the drive lever can come some frames after the brake lever's,
    // and power needs one at neutral.
    sleep(100);
    World { game, app, desk }
}

impl World {
    fn full_power(&mut self) {
        self.desk.drive(1.0);
        self.game.expect(HANDLE, 1.0, 1000);
    }

    /// Power stays off with the lever still pushed, and comes back after neutral.
    fn needs_neutral(&mut self) {
        self.game.stays(HANDLE, 0.0, 700);
        self.desk.drive(0.0);
        sleep(300);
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
    let topics = w.game.topics(Instant::now() - Duration::from_secs(60));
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
    w.desk.tell("gpio 14 0");
    w.game.expect(LIGHTS, 0.0, 1000);
    w.desk.tell("gpio 14 1");
    w.done(format!("lever to its end {lever:.0?}, button {button:.0?}"))
}

/// Wait for a text on the screen.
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

/// Gauges and lamps of the game on the desk, and a vehicle function chosen on the screen.
fn screen() -> String {
    let mut w = world();
    w.game.report("physics_output_impuls/pipe_pressure", 5.0);
    w.game.report("physics_output_impuls/shp", 1.0);
    shows(&mut w.desk, "5.0 bar");
    shows(&mut w.desk, "SHP");
    // The lamp in the acknowledge button is the seventh output of the main board.
    wait("lit button", Duration::from_secs(2), || {
        w.desk.lamps().starts_with("1 040")
    });
    w.game.report("physics_output_impuls/shp", 0.0);
    wait("dark button", Duration::from_secs(2), || {
        w.desk.lamps().starts_with("1 000")
    });

    w.desk.turn(1);
    shows(&mut w.desk, "Cab active");
    w.desk.push();
    w.desk.turn(1);
    w.desk.push();
    w.game.expect(CAB, 1.0, 1000);
    shows(&mut w.desk, "On");

    // Without the game nothing old may stay on the screen or in the buttons.
    w.game.report("physics_output_impuls/shp", 1.0);
    wait("lit button", Duration::from_secs(2), || {
        w.desk.lamps().starts_with("1 040")
    });
    w.game.stop();
    let dark = wait("dark button", Duration::from_secs(4), || {
        w.desk.lamps().starts_with("1 000")
    });
    shows(&mut w.desk, "Waiting for SimRail");
    w.done(format!("lamps dark {dark:.1?} after the end of the game"))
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
    w.desk.drive(0.0);
    sleep(300);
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
    let mut w = world();
    let key = w.app.learned();
    let refused = |r: Result<_, String>| r.err().expect("refused");
    assert!(refused(App::knock(&w.desk, "abcdefghjkmn")).contains("DATA cable"));
    w.app.go_wireless(&w.desk);
    w.full_power();
    assert!(refused(App::knock(&w.desk, &key)).contains("Another computer"));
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
            .ask(path, "@home=1&@key=abcdefghjkmn&@login=dragonbridge:x");
        assert!(wrong.starts_with("401") && !wrong.contains(&key), "{path}");
    }
    let ask = |w: &mut World, form: String| w.desk.ask("/api/config", &form);
    assert!(ask(&mut w, format!("@home=1&@key={key}")).starts_with("200"));
    assert!(ask(&mut w, format!("@home=1&@login=dragonbridge:{key}")).starts_with("200"));
    assert!(
        ask(&mut w, String::new()).starts_with("200"),
        "over the cable"
    );

    // A new password ends the connection, and the old one is worth nothing.
    assert!(w.desk.ask("/wifi/key", "").starts_with("200"));
    w.app.wait_lost(4000);
    assert!(refused(App::knock(&w.desk, &key)).contains("DATA cable"));
    w.app.connect_usb(&w.desk);
    wait("new password", Duration::from_secs(5), || {
        w.app.learned() != key
    });
    w.desk.drive(0.0);
    sleep(300);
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
    sleep(300);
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

    // The controller is connected only when the game runs already.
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
                .since(Instant::now() - Duration::from_millis(700), HANDLE)
                .contains(&-1.0)
        );
    }
    w.done(String::new())
}

/// The game stops reading for a while. The last word it gets has to be the true one.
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
    // Cab active is the second function on the second page.
    w.desk.turn(1);
    shows(&mut w.desk, "Cab active");
    w.desk.push();
    w.desk.turn(1);
    sleep(100);
    let start = Instant::now();
    w.desk.push();
    w.game.expect(CAB, 1.0, 1000);
    // With the next frame. Without one the lost link does it.
    w.game.expect(HANDLE, 0.0, SILENCE_MS);
    sleep(1500);
    // The other cab hears of both levers, and gets no power.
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

    // A dead sensor does not release it either.
    w.desk.tell("sensor 0 0");
    w.game.stays(STOP, 1.0, 2500);
    w.desk.tell("sensor 0 1");
    w.game.stays(STOP, 1.0, 1500);

    w.desk.drive(0.0);
    w.game.expect(STOP, -1.0, 1000);
    // From full power in one pull.
    w.full_power();
    w.desk.emergency();
    let pulled = w.game.expect(STOP, 1.0, 500);
    w.done(format!(
        "pressed after {pressed:.0?}, from full power {pulled:.0?}"
    ))
}

fn sensor_failure() -> String {
    let mut w = world();
    let mut notes = String::new();
    for (name, dead, alive) in [
        ("no sensor", "sensor 0 0", "sensor 0 1"),
        ("no magnet", "magnet 0 0", "magnet 0 1"),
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
        notes += &format!("{name}: power off after {off:.1?}. ");
        sleep(500);
        // The desk is still there: only the lever is gone.
        assert!(w.app.state().serial_connected);
        assert!(
            w.app.state().drive_held.is_empty(),
            "{name}: the desk went silent"
        );
        w.desk.tell(alive);
        sleep(1200);
        w.needs_neutral();
        w.desk.drive(0.0);
        sleep(300);
    }
    // Without its magnet the sensor reports any angle: none of them may count.
    w.desk.tell("magnet 0 0");
    w.desk.drive(1.0);
    w.game.stays(HANDLE, 0.0, 1500);
    w.desk.drive(0.0);
    w.desk.tell("magnet 0 1");
    sleep(1200);
    // A brake keeps its position.
    w.desk.brake(0.6);
    w.game.expect(BRAKE, 3.0, 1000);
    w.desk.tell("sensor 1 0");
    w.game.stays(BRAKE, 3.0, 2500);
    // The other lever is as good as before.
    w.full_power();
    w.done(notes)
}

/// A module without power for a moment, and one that never comes back, while its buttons are held.
fn module_failure() -> String {
    let mut w = world();
    let panto = "physics_input_impuls/pantograph_set_rq";
    w.desk.press(38, true);
    w.game.expect(panto, 2.0, 500);
    w.desk.tell("module 4 0");
    let released = w.game.expect(panto, 1.0, 1500);
    w.desk.press(38, false);
    w.desk.tell("module 4 1");
    sleep(1200);
    w.desk.press(38, true);
    w.game.expect(panto, 2.0, 500);
    w.desk.tell("bus 0");
    let hung = w.game.expect(panto, 1.0, 1500);
    w.desk.press(38, false);
    w.desk.tell("bus 1");
    sleep(1200);
    w.desk.drive(0.0);
    sleep(300);
    w.full_power();
    w.done(format!("buttons of a lost module released after {released:.0?}, on a ribbon that hangs after {hung:.0?}"))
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
    assert_eq!((w.game.last(sand), w.game.last(spring)), (None, None));

    // A bouncing contact is one press.
    w.desk.press(60, false);
    sleep(100);
    let start = Instant::now();
    for i in 0..21 {
        w.desk.press(6, i % 2 == 0);
        sleep(3);
    }
    sleep(200);
    let ack = w
        .game
        .since(start, "physics_input_impuls/security_system_button");
    assert_eq!(ack, [1.0]);
    w.done(String::new())
}

/// A function of the screen is let go of after half a second, also when the desk is disconnected before that.
fn pulse_and_disconnect() -> String {
    let mut w = world();
    w.desk.turn(1);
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
    w.desk.turn(1);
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
        w.game.since(Instant::now() - Duration::from_secs(5), CAB),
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
    if !desk.screen().contains(">Cab active") {
        // From the top of the list, wherever it was left.
        desk.turn(-32);
        desk.turn(1);
    }
    shows(desk, ">Cab active");
}

/// Like a short gap, but longer than the second after which the link counts as lost: the press is too old now.
fn press_in_a_long_gap() -> String {
    let mut w = world();
    w.app.go_wireless(&w.desk);
    w.desk.turn(1);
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
    w.desk.turn(1);
    select_cab(&mut w.desk);
    let start = Instant::now();
    w.desk.tell("stall 2500");
    sleep(100);
    w.desk.push();
    sleep(3000);
    assert!(
        !w.game.topics(start).contains(&CAB.to_string()),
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
    let port = serialport::new(desk.usb(), 0).timeout(Duration::from_millis(50));
    let mut port = port.open_native().unwrap();
    let function = dragon_bridge::serial::protocol::with_checksum("$M,0,p,0,?,Test");
    // The screen forgets a function after three seconds.
    let pause = |port: &mut serialport::TTYPort, ms: u64| {
        for _ in 0..ms / 250 {
            port.write_all(function.as_bytes()).unwrap();
            sleep(250);
        }
    };
    let events = |port: &mut serialport::TTYPort| {
        let (mut all, mut buf, start) = (Vec::new(), [0; 4096], Instant::now());
        while start.elapsed() < Duration::from_millis(500) {
            let n = port.read(&mut buf).unwrap_or(0);
            all.extend_from_slice(&buf[..n]);
        }
        String::from_utf8_lossy(&all).matches("$E,0,P").count()
    };
    pause(&mut port, 500);
    events(&mut port);
    desk.turn(1);
    shows(&mut desk, "Test");
    desk.push();
    // All buffers are full after this.
    pause(&mut port, 3000);
    desk.push();
    pause(&mut port, 2000);
    let old = events(&mut port);
    pause(&mut port, 250);
    desk.push();
    let new = events(&mut port);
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
        w.desk.turn(1);
        select_cab(&mut w.desk);
        w.full_power();
        let start = Instant::now();
        w.app.frozen.store(true, Ordering::Relaxed);
        for _ in 0..2 {
            w.desk.push();
            w.desk.press(37, true);
            sleep(100);
            w.desk.press(37, false);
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
        w.desk.press(37, true);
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

/// A lever is set up while its ribbon hangs: the position from before must not become an end of the travel.
fn calibrate_without_bus() -> String {
    let mut desk = Desk::fresh();
    let uncalibrated = "\"status\":4";
    let working = |desk: &mut Desk| desk.ask("/api/state", "").matches(uncalibrated).count();
    wait("sensors", Duration::from_secs(5), || {
        working(&mut desk) == 2
    });
    desk.tell("bus 0");
    sleep(1500);
    desk.emergency();
    let answer = desk.ask("/api/calibrate", "lever=0&point=low");
    assert!(answer.starts_with("400"), "{answer}");
    desk.tell("bus 1");
    wait("sensors", Duration::from_secs(5), || {
        working(&mut desk) == 2
    });
    let answer = desk.ask("/api/calibrate", "lever=0&point=low");
    assert_eq!(answer, "200 OK");
    assert!(desk.ask("/api/config", "").contains("\"low\":300"));
    desk.check();
    String::new()
}

/// Pushed and then turned while core 0 is busy: the function that was selected acts, not the next one.
fn knob_order() -> String {
    let mut w = world();
    w.desk.turn(1);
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
    let topics = w.game.topics(Instant::now() - Duration::from_secs(60));
    assert!(!topics.iter().any(|t| t.ends_with("/pantograph_set_rq")));
    w.done(String::new())
}

/// The Pico restarts by itself while the lever is in power.
fn restart_in_power() -> String {
    let mut w = world();
    w.full_power();
    w.desk.forget_usb();
    // Settings that need a restart, as saved on the web page. Everything else in the form stays.
    let config = w.desk.ask("/api/config", "");
    let config: serde_json::Value =
        serde_json::from_str(config.split_once(' ').unwrap().1).unwrap();
    let mut form = format!(
        "revision={}&layout=1&was=1&language=1&brightness=70&direction={}",
        config["revision"], config["direction"]
    );
    for (i, lever) in config["levers"].as_array().unwrap().iter().enumerate() {
        let brake = &lever["brake"];
        form += &format!(
            "&source{i}={}&zone{i}={}&emergency{i}={}&brake{i}={brake}",
            lever["source"], lever["zone"], lever["emergency"]
        );
    }
    assert!(w.desk.ask("/save", &form).starts_with("200"));
    let off = w.game.expect(HANDLE, 0.0, 2500);
    w.app.wait_lost(2000);
    w.app.connect_usb(&w.desk);
    assert!(w.desk.ask("/api/config", "").contains("\"brightness\":70"));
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
    let mut game = Game::new();
    game.start();
    let app = App::new(game.port, "impuls2");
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
    desk.tell("contact 0 0 1");
    wait("module button", Duration::from_secs(2), || {
        pressed(&app) == 1 << 16
    });
    desk.tell("module 0 0");
    wait("release", Duration::from_secs(2), || pressed(&app) == 0);

    // The key switch changes the cab: no power until the lever was at zero.
    button(&mut desk, 15, true);
    game.expect(CAB, 1.0, 500);
    game.expect(HANDLE, 0.0, 200);
    game.stays(HANDLE, 0.0, 1300);

    // Its button calibrates a lever that does not reach the ends of its potentiometer.
    desk.tell("pot 0 2000");
    desk.tell("gpio 17 0");
    sleep(3300);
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

/// HapticStatus in src-firmware/firmware/haptic_link.h.
mod motor {
    pub const RUNNING: u8 = 1;
    pub const SETTING_UP: u8 = 4;
    pub const NEEDS_SETUP: u8 = 5;
    pub const PARKED: u8 = 6;
    pub const NO_CHARGER: u8 = 7;
    pub const SILENT: u8 = 9;
    pub const WRONG_VERSION: u8 = 10;
}

fn motors(desk: &mut Desk) -> Vec<u64> {
    let answer = desk.ask("/api/state", "");
    let state: serde_json::Value = serde_json::from_str(answer.split_once(' ').unwrap().1).unwrap();
    let levers = state["levers"].as_array().unwrap();
    levers
        .iter()
        .map(|l| l["motor"].as_u64().unwrap())
        .collect()
}

fn motor_is(desk: &mut Desk, lever: usize, wanted: u8, seconds: u64) {
    let start = Instant::now();
    loop {
        let now = motors(desk)[lever];
        if now == u64::from(wanted) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(seconds),
            "motor {lever} is at {now}, not {wanted}"
        );
        sleep(50);
    }
}

/// Both levers have a motor that has checked itself, then the game starts. Power needs a moment at neutral.
fn haptic_world() -> World {
    let mut game = Game::new();
    let app = App::new(game.port, "impuls2-desk");
    let mut desk = Desk::new();
    desk.neutral_in_middle();
    desk.brake(0.0);
    for lever in [0, 1] {
        desk.tell(&format!("haptic {lever} on"));
        desk.tell(&format!("letgo {lever}"));
    }
    motor_is(&mut desk, 0, motor::RUNNING, 30);
    motor_is(&mut desk, 1, motor::RUNNING, 30);
    game.start();
    app.connect_usb(&desk);
    app.wait_game();
    desk.drive(0.0);
    game.expect(HANDLE, 0.0, 2000);
    sleep(300);
    World { game, app, desk }
}

/// The hand brings the brake lever to BR, which springs back to 0. Places as in desk.rs: 1 is the emergency brake.
const BRAKING: f64 = 0.78;

/// REL, on the other side of 0.
const RELEASING: f64 = 0.34;

/// The motors make the notches and the spring-back, and the game gets the angle of the AS5600.
fn haptic_lever() -> String {
    let mut w = haptic_world();
    assert!(
        w.desk
            .ask("/api/config", "")
            .contains("\"brake\":1,\"feel\":10")
    );
    // An app that read the settings before the board was found stores a lever without a feel.
    let form = "lever=1&zone=0&emergency=0&brake=1&feel=0";
    assert_eq!(w.desk.ask("/api/lever", form), "200 OK");
    // An app that read the settings before this change must not undo it.
    let old = w.desk.ask("/api/lever", &format!("{form}&revision=0"));
    assert!(old.starts_with("409"), "{old}");
    assert!(
        w.desk
            .ask("/api/config", "")
            .contains("\"brake\":1,\"feel\":10")
    );
    w.full_power();
    // Let go near the notch: it pulls the lever to 0.
    w.desk.tell("angle 0 3907");
    sleep(400);
    w.desk.tell("letgo 0");
    w.game.expect(HANDLE, 0.0, 1000);
    // The brake springs back to its position 0, the third of six.
    w.desk.brake(BRAKING);
    w.game.expect(BRAKE, 4.0, 1000);
    sleep(300); // the hand arrives and stops, or it would throw the lever
    w.desk.tell("letgo 1");
    let back = w.game.expect(BRAKE, 3.0, 1000);
    w.game.stays(BRAKE, 3.0, 500);
    w.desk.emergency();
    w.game.expect(STOP, 1.0, 1000);
    w.desk.drive(0.0);
    w.game.expect(STOP, -1.0, 1500);
    assert_eq!(motors(&mut w.desk)[..2], [1, 1]);
    w.done(format!("back at 0 after {back:.0?}"))
}

/// A board that goes away while the lever is held at a position that springs back, and at the emergency brake.
fn haptic_dead() -> String {
    let mut w = haptic_world();
    w.desk.brake(BRAKING);
    w.game.expect(BRAKE, 4.0, 1000);
    sleep(300); // the hand arrives, or the lever would stay on its way
    w.desk.tell("haptic 1 off");
    motor_is(&mut w.desk, 1, motor::SILENT, 3);
    shows(&mut w.desk, "motor board is silent");
    shows(&mut w.desk, "no spring-back");
    // The hand still brakes, for as long as the lever stands there.
    w.game.stays(BRAKE, 4.0, 1500);
    // The rest position is for the game. A calibration needs what the sensor sees.
    let answer = w.desk.ask("/api/state", "");
    let state: serde_json::Value = serde_json::from_str(answer.split_once(' ').unwrap().1).unwrap();
    let raw = state["levers"][1]["raw"].as_i64().unwrap();
    // The hand gave way to the motor by up to a degree or two. The rest position is 200 counts away.
    assert!((raw - 3686).abs() < 25, "the sensor reads {raw}");
    // A releasing position springs back towards more brake, so there the rest position counts.
    w.desk.brake(RELEASING);
    w.game.expect(BRAKE, 3.0, 1000);
    w.game.stays(BRAKE, 3.0, 500);
    // The lever still works by hand, and its last position is still the emergency brake.
    w.desk.brake(1.0);
    w.game.expect(BRAKE, 5.0, 1000);
    w.desk.brake(0.0);
    w.game.expect(BRAKE, 0.0, 1000);

    w.desk.emergency();
    w.game.expect(STOP, 1.0, 1000);
    w.desk.tell("haptic 0 off");
    w.game.stays(STOP, 1.0, 1500);
    w.desk.drive(0.0);
    w.game.expect(STOP, -1.0, 1000);
    w.full_power();
    w.done(String::new())
}

/// The program of a board hangs in the middle of a transfer. The ribbon is free again after some milliseconds.
fn haptic_hangs() -> String {
    let mut w = haptic_world();
    w.full_power();
    let start = Instant::now();
    w.desk.tell("haptic 1 hang");
    motor_is(&mut w.desk, 1, motor::SILENT, 3);
    let since = w.game.since(start, HANDLE);
    assert!(
        since.iter().all(|v| *v == 1.0),
        "the drive lever moved: {since:?}"
    );
    w.desk.drive(-1.0);
    w.game.expect(HANDLE, -1.0, 1000);
    w.desk.press(8, true);
    w.game.expect(HORN, 1.0, 500);
    w.desk.press(8, false);
    w.done(String::new())
}

/// The output of the power board switches itself off: the desk asks for it again.
fn haptic_supply() -> String {
    let mut w = haptic_world();
    w.desk.drive(1.0);
    w.game.expect(HANDLE, 1.0, 1000);
    w.desk.tell("haptic 0 trip");
    let start = Instant::now();
    while motors(&mut w.desk)[0] == 1 {
        assert!(start.elapsed() < Duration::from_secs(2), "nobody noticed");
        sleep(10);
    }
    motor_is(&mut w.desk, 0, motor::RUNNING, 5);
    let back = start.elapsed();
    assert!(back > Duration::from_millis(500));
    w.game.stays(HANDLE, 1.0, 100);
    w.done(format!("works again after {back:.0?}"))
}

/// The power board is silent for a while and leaves its 20 V on: the desk counts on nothing it cannot see, and swaps no cables.
fn haptic_power_silent() -> String {
    let mut w = haptic_world();
    w.desk.tell("power 0");
    let start = Instant::now();
    while motors(&mut w.desk)[0] == u64::from(motor::RUNNING) {
        assert!(start.elapsed() < Duration::from_secs(2), "nobody noticed");
        sleep(10);
    }
    sleep(2000);
    w.desk.tell("power 1");
    motor_is(&mut w.desk, 0, motor::RUNNING, 5);
    motor_is(&mut w.desk, 1, motor::RUNNING, 5);
    w.done(String::new())
}

/// Another charger in the middle of a drive: no motor, no lamp, everything else works.
fn haptic_weak_charger() -> String {
    let mut w = haptic_world();
    w.desk.brake(BRAKING);
    w.game.expect(BRAKE, 4.0, 1000);
    w.desk.tell("charger 0");
    motor_is(&mut w.desk, 0, motor::NO_CHARGER, 2);
    w.game.stays(BRAKE, 4.0, 500);
    shows(&mut w.desk, "Needs USB-C 20 V 3 A");
    w.full_power();
    w.desk.drive(-1.0);
    w.game.expect(HANDLE, -1.0, 1000);
    w.desk.tell("charger 1");
    motor_is(&mut w.desk, 0, motor::RUNNING, 5);
    w.done(String::new())
}

/// A board with a protocol of the future gets the firmware this desk has for it.
fn haptic_version() -> String {
    let mut desk = Desk::new();
    desk.tell("haptic 0 newer");
    motor_is(&mut desk, 0, motor::WRONG_VERSION, 10);
    shows(&mut desk, "zaktualizuj silnik");
    let start = Instant::now();
    while !desk
        .ask("/api/motor", "lever=0&order=update")
        .starts_with("200")
    {
        assert!(start.elapsed() < Duration::from_secs(20));
        sleep(200);
    }
    let start = Instant::now();
    motor_is(&mut desk, 0, motor::RUNNING, 20);
    desk.check();
    format!("works {:.1?} after the order", start.elapsed())
}

/// The cable at DATA is pulled in the middle of a drive. POWER feeds the desk, so the notches stay, and nothing moves by itself.
fn haptic_data_pulled() -> String {
    let mut w = haptic_world();
    w.full_power();
    w.desk.forget_usb();
    w.desk.tell("usb 0");
    w.game.expect(HANDLE, 0.0, SILENCE_MS);
    w.app.wait_lost(1500);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(7) {
        assert_eq!(motors(&mut w.desk)[..2], [1, 1]);
        sleep(100);
    }
    w.desk.tell("usb 1");
    w.app.connect_usb(&w.desk);
    w.needs_neutral();
    w.done(String::new())
}

/// A new board: the user starts the full check, but not while the game runs. The game gets nothing of the movement.
fn haptic_setup() -> String {
    let mut w = world();
    w.desk.tell("haptic 0 new");
    motor_is(&mut w.desk, 0, motor::NEEDS_SETUP, 8);
    let refused = w.desk.ask("/api/motor", "lever=0&order=setup");
    assert!(refused.starts_with("400 Close the game first"), "{refused}");
    // A board that knows its lever waits with its short check as well.
    w.desk.tell("haptic 1 on");
    motor_is(&mut w.desk, 1, motor::PARKED, 8);
    w.game.stop();
    motor_is(&mut w.desk, 1, motor::RUNNING, 30);
    w.desk.drive(0.0);
    sleep(400);
    w.desk.tell("letgo 0");
    sleep(500); // the order waits until the hand was away for three seconds
    let start = Instant::now();
    let order = w.desk.ask("/api/motor", "lever=0&order=setup");
    assert!(order.starts_with("200"), "{order}");
    shows(&mut w.desk, "moves soon! let go");
    motor_is(&mut w.desk, 0, motor::SETTING_UP, 5);
    assert!(start.elapsed() > Duration::from_millis(2500));
    while motors(&mut w.desk)[0] == 4 {
        let state = w.app.state().controller_state.clone();
        assert_eq!(
            state.axes[0], 8192,
            "the check moves the lever for the game"
        );
        assert_eq!(
            state.buttons >> 9 & 1,
            0,
            "the check presses the emergency brake"
        );
        assert!(start.elapsed() < Duration::from_secs(40));
        sleep(20);
    }
    motor_is(&mut w.desk, 0, motor::RUNNING, 5);
    w.done(format!("full check took {:.0?}", start.elapsed()))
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
    sleep(500);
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
    w.desk.drive(0.0);
    sleep(300);
    w.full_power();
    w.done(String::new())
}

/// Every bundled desk profile: a start in power, neutral, power, emergency brake, lost link.
fn vehicles() -> String {
    let w = world();
    let World {
        game,
        app,
        mut desk,
    } = w;
    let mut count = 0;
    for entry in std::fs::read_dir(dragon_bridge::profile::profiles_dir()).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        let Ok(profile) = serde_json::from_str::<ControllerProfile>(&text) else {
            continue;
        };
        if !profile.name.ends_with("-desk") {
            continue;
        }
        count += 1;
        let name = &profile.name;
        let axis = &profile.axes[0];
        let off = axis.power_off().unwrap() as f32;
        let full = axis.output_value(1.0) as f32;
        let stop = profile.buttons.iter().find(|b| b.index == 9).unwrap();
        desk.drive(1.0);
        sleep(300);
        app.choose(name);
        app.wait_game();
        sleep(300);
        game.stays(&axis.mqtt_topic, off, 300);
        desk.drive(0.0);
        sleep(300);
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

/// A driver who never rests, across the wrap of the 32-bit clock. VIRTUAL_DESK_MINUTES makes it longer.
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
        w.desk.brake((round % 6) as f64 / 5.0);
        w.game.expect(BRAKE, (round % 6) as f32, 1000);
        w.desk.drive(0.0);
        w.game.expect(HANDLE, 0.0, 1000);
        w.desk.turn(if round % 2 == 0 { 1 } else { -1 });
        let lit = if round % 2 == 0 { "1 000" } else { "1 040" };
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
