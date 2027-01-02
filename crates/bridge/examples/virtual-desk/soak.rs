//! Hours of driving with random but repeatable inputs, broken links and restarts: `cargo tool virtual-desk soak`.
//! `VIRTUAL_DESK_MINUTES` sets the length (180), `VIRTUAL_DESK_SEED` the inputs (1). Every step checks that there is no power
//! without the desk, that no button stays pressed, and that levers and game agree in the end.
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use cab_bridge::models::same_value;

use crate::damage::Random;
use crate::desk::{Desk, memory};
use crate::scenarios::{
    BRAKE, CAB, HANDLE, LIGHTS, MAIN_SWITCH, STOP, World, at_neutral, select_cab, world,
};
use crate::{sleep, wait};

/// Long enough for a computer that is busy with something else. What it really takes is in the report.
const LIMIT_MS: u64 = 3000;

/// A button of the desk and what it sends.
struct Button {
    bit: u8,
    field: &'static str,
    on: f32,
    off: f32,
}

const fn button(bit: u8, field: &'static str, on: f32, off: f32) -> Button {
    Button {
        bit,
        field,
        on,
        off,
    }
}

const BUTTONS: [Button; 7] = [
    button(0, "direction_rq", 1.0, 0.0),
    button(1, "direction_rq", 2.0, 0.0),
    button(2, "direction_rq", -1.0, 0.0),
    button(6, "security_system_button", 1.0, 0.0),
    button(7, "sanding_rq", 1.0, 0.0),
    button(8, "horn", 1.0, 0.0),
    button(36, "main_switch", 1.0, 0.0),
];

fn topic(field: &str) -> String {
    format!("physics_input_impuls/{field}")
}

/// Milliseconds something took, for the report.
#[derive(Default)]
struct Times(Vec<f32>);

impl Times {
    fn add(&mut self, time: Duration) {
        self.0.push(time.as_secs_f32() * 1000.0);
    }
    fn report(&self) -> String {
        let mut all = self.0.clone();
        if all.is_empty() {
            return "none".into();
        }
        all.sort_by(f32::total_cmp);
        let at = |part: f32| all[((all.len() - 1) as f32 * part) as usize];
        let (half, most, rare, max) = (at(0.5), at(0.95), at(0.99), at(1.0));
        format!(
            "{} times, half within {half:.0} ms, 95 % {most:.0}, 99 % {rare:.0}, longest {max:.0}",
            all.len()
        )
    }
}

struct Soak {
    w: World,
    random: Random,
    wifi: bool,
    /// The Pico may lose its power. Later not any more, to watch the memory of one long life.
    restarts: bool,
    /// Until the game hears of a move, and until it has the new place.
    lever: Times,
    place: Times,
    button: Times,
    silence: Times,
    error: Times,
}

/// What the game gets for a place of the drive lever: a neutral zone of 7 % of the travel, 1 % left at the ends.
fn expected(place: f64) -> f32 {
    let part = if place < 0.0 {
        (place * 0.35 + 0.07) / 0.275
    } else {
        (place * 0.5 - 0.07) / 0.42
    };
    if (place < 0.0) == (part < 0.0) {
        part.clamp(-1.0, 1.0) as f32
    } else {
        0.0
    }
}

impl Soak {
    fn chance(&mut self, percent: usize) -> bool {
        self.random.below(100) < percent
    }
    fn between(&mut self, from: u64, to: u64) -> u64 {
        from + self.random.below((to - from) as usize) as u64
    }

    fn settled(&self, place: f64) {
        let value = expected(place);
        // Neutral has to be exactly 0, but not at the edge of its zone, at 0.14 and -0.20.
        let neutral = (-0.19..0.13).contains(&place);
        let near = |v: f32| (v - value).abs() < 0.012 && (v == 0.0 || !neutral);
        let what = format!("drive_handle near {value} for {place}");
        wait(&what, Duration::from_millis(LIMIT_MS), || {
            self.w.game.last(HANDLE).is_some_and(near)
        });
    }

    /// Move the lever, and measure until the game hears of it.
    fn drive(&mut self, place: f64) {
        let before = self.w.game.last(HANDLE);
        let start = Instant::now();
        self.w.desk.drive(place);
        self.settled(place);
        if before.is_some_and(|b| (b - expected(place)).abs() > 0.1) {
            self.place.add(start.elapsed());
            self.lever
                .add(self.w.game.first(start, HANDLE).unwrap() - start);
        }
    }

    fn any_place(&mut self) -> f64 {
        self.random.below(2001) as f64 / 1000.0 - 1.0
    }

    fn power(&mut self) {
        let place = 0.4 + self.random.below(600) as f64 / 1000.0;
        self.drive(place);
    }

    /// A button for a moment.
    fn press(&mut self) {
        let Button {
            bit,
            field,
            on,
            off,
        } = BUTTONS[self.random.below(BUTTONS.len())];
        let start = Instant::now();
        self.w.desk.press(bit, true);
        self.w.game.expect(&topic(field), on, LIMIT_MS);
        self.button
            .add(self.w.game.first(start, &topic(field)).unwrap() - start);
        sleep(self.between(20, 400));
        self.w.desk.press(bit, false);
        self.w.game.expect(&topic(field), off, LIMIT_MS);
    }

    fn all_released(&self) {
        for Button { field, off, .. } in BUTTONS {
            let last = || self.w.game.last(&topic(field));
            let what = format!("release of {field}");
            wait(&what, Duration::from_millis(LIMIT_MS), || {
                last().is_none_or(|v| same_value(v.into(), off.into()))
            });
        }
    }

    fn connect(&mut self) {
        if self.wifi {
            let joined = "\"wifi\":\"127.0.0.1\"";
            wait("Wi-Fi", Duration::from_secs(40), || {
                self.w.desk.ask("/api/state", "").contains(joined)
            });
            self.w.app.connect_wifi(&self.w.desk);
        } else {
            self.w.app.connect_usb(&self.w.desk);
            self.w.app.learned();
        }
    }

    fn reconnect_if_lost(&mut self) {
        // The app may be about to notice it.
        sleep(150);
        if !self.w.app.state().serial_connected {
            self.connect();
        }
    }

    /// After a break with the lever still in power: nothing until it was at neutral.
    fn hold_and_free(&mut self) {
        let ms = self.between(200, 900);
        sleep(ms);
        self.all_released();
        self.drive(0.0);
        at_neutral(&mut self.w.desk, &self.w.app);
        self.w.game.forbid(None);
        self.power();
    }

    /// One of the ways in which the desk, the link or the game goes away while the driver gives power, maybe with a
    /// button pressed.
    fn broken(&mut self) -> String {
        self.power();
        let held = &BUTTONS[self.random.below(BUTTONS.len())];
        let hold = self.chance(50);
        if hold {
            self.w.desk.press(held.bit, true);
            self.w.game.expect(&topic(held.field), held.on, LIMIT_MS);
        }
        let ms = self.between(1200, 5000);
        let start = Instant::now();
        let kind = self.random.below(if self.restarts { 9 } else { 7 });
        // A hanging app lets go of the button in the hang, and a Pico without power has forgotten it.
        let lets_go = !matches!(kind, 1 | 7);
        let name = match kind {
            0 => self.silent_cable(start, ms),
            1 => self.app_hangs(start, ms, hold.then_some(held.bit)),
            2 if self.wifi => self.wifi_away(start, ms),
            2 => self.usb_unplugged(start, ms),
            3 => self.other_link(start),
            4 => self.game_restarted(ms),
            5 | 6 => self.dead_sensor(start, ms),
            7 => self.power_lost(start),
            _ => self.pico_restarted(start),
        };
        self.reconnect_if_lost();
        if hold && lets_go {
            self.w.desk.press(held.bit, false);
        }
        self.hold_and_free();
        let held = if hold { held.field } else { "nothing" };
        format!("{name} for {ms} ms, {held} pressed")
    }

    fn silent_cable(&mut self, start: Instant, ms: u64) -> &'static str {
        self.w.app.cut.store(true, Ordering::Relaxed);
        let off = self.link_gone(start);
        self.silence.add(off);
        sleep(ms);
        self.w.app.cut.store(false, Ordering::Relaxed);
        "silent cable"
    }

    fn app_hangs(&mut self, start: Instant, ms: u64, held: Option<u8>) -> &'static str {
        self.w.app.frozen.store(true, Ordering::Relaxed);
        // On USB the buffers are full after a moment, on Wi-Fi the app finds it later.
        let braked = self.chance(50);
        if braked {
            self.w.desk.emergency();
            sleep(300);
            self.w.desk.drive(1.0);
        }
        sleep(ms);
        if let Some(bit) = held {
            self.w.desk.press(bit, false);
        }
        self.w.app.frozen.store(false, Ordering::Relaxed);
        self.gone(start);
        if braked && self.wifi {
            self.w.game.expect(STOP, 1.0, LIMIT_MS);
        }
        let released = || {
            let last = self.w.game.last(STOP);
            last.is_none_or(|v| same_value(v.into(), -1.0))
        };
        wait(
            "release of the emergency brake",
            Duration::from_millis(LIMIT_MS),
            released,
        );
        if braked {
            "app hangs, emergency brake in it"
        } else {
            "app hangs"
        }
    }

    fn wifi_away(&mut self, start: Instant, ms: u64) -> &'static str {
        self.w.desk.tell("wifi 0");
        let off = self.link_gone(start);
        self.silence.add(off);
        sleep(ms);
        self.w.desk.tell("wifi 1");
        "Wi-Fi away"
    }

    fn usb_unplugged(&mut self, start: Instant, ms: u64) -> &'static str {
        self.w.desk.forget_usb();
        self.w.desk.tell("usb 0");
        let off = self.link_gone(start);
        self.error.add(off);
        sleep(ms);
        self.w.desk.tell("usb 1");
        "USB unplugged"
    }

    fn other_link(&mut self, start: Instant) -> &'static str {
        self.w.app.disconnect();
        let off = self.link_gone(start);
        self.error.add(off);
        self.wifi = !self.wifi;
        "other link"
    }

    fn game_restarted(&mut self, ms: u64) -> &'static str {
        self.w.game.forbid(Some(HANDLE));
        self.w.game.stop();
        sleep(ms);
        self.w.game.start();
        wait("game", Duration::from_secs(10), || {
            self.w.app.state().mqtt_connected
        });
        "game restarted"
    }

    fn dead_sensor(&mut self, start: Instant, ms: u64) -> &'static str {
        let (dead, alive) = [
            ("ribbon 0 0", "ribbon 0 1"),
            ("module 0 0", "module 0 1"),
            ("bus 0", "bus 1"),
        ][self.random.below(3)];
        self.w.desk.tell(dead);
        self.gone(start);
        self.silence.add(start.elapsed());
        sleep(ms);
        self.w.desk.tell(alive);
        self.w.desk.wait_levers(1);
        dead
    }

    fn power_lost(&mut self, start: Instant) -> &'static str {
        self.w.desk.lose_power();
        let off = self.link_gone(start);
        self.error.add(off);
        self.w.desk.power_on();
        self.w.desk.tell("gentle");
        self.w.desk.drive(1.0);
        "power lost"
    }

    fn pico_restarted(&mut self, start: Instant) -> &'static str {
        self.w.desk.forget_usb();
        self.w.desk.tell("restart");
        let off = self.link_gone(start);
        self.error.add(off);
        self.w.desk.usb();
        self.w.desk.wait_levers(1);
        "Pico restarted"
    }

    /// The power is off, and has to stay off. A lever that was braking already goes on with it.
    fn gone(&self, start: Instant) {
        let off = || self.w.game.last(HANDLE).is_some_and(|v| v <= 0.0);
        wait(
            "end of the power",
            Duration::from_millis(LIMIT_MS + 5000),
            off,
        );
        self.w.game.forbid(Some(HANDLE));
        assert!(start.elapsed() < Duration::from_millis(LIMIT_MS + 5000));
    }

    /// The same without the desk: its buttons are let go of too, also the one that is still held.
    fn link_gone(&self, start: Instant) -> Duration {
        self.gone(start);
        let off = start.elapsed();
        self.all_released();
        off
    }

    /// Too short to count as lost.
    fn short_gap(&mut self) -> String {
        self.power();
        let ms = self.between(50, 600);
        self.w.app.cut.store(true, Ordering::Relaxed);
        sleep(ms / 2);
        let place = self.any_place();
        self.w.desk.drive(place);
        sleep(ms / 2);
        self.w.app.cut.store(false, Ordering::Relaxed);
        sleep(300);
        // On a busy computer it may have counted.
        if !self.w.app.state().drive_held.is_empty() {
            self.drive(0.0);
            at_neutral(&mut self.w.desk, &self.w.app);
        }
        self.drive(place);
        format!("gap of {ms} ms")
    }

    fn emergency(&mut self) -> String {
        self.w.desk.emergency();
        self.w.game.expect(STOP, 1.0, LIMIT_MS);
        let cut = self.chance(50);
        if cut {
            self.w.app.cut.store(true, Ordering::Relaxed);
            self.w.game.stays(STOP, 1.0, 1500);
            self.w.app.cut.store(false, Ordering::Relaxed);
            self.w.game.stays(STOP, 1.0, 400);
        }
        self.drive(0.0);
        self.w.game.expect(STOP, -1.0, LIMIT_MS);
        format!("emergency brake, link lost in it: {cut}")
    }

    fn vehicle_page(&mut self) {
        // A desk that started again shows its first page. The functions are on the second.
        let mut screen = String::new();
        wait("vehicle", Duration::from_secs(8), || {
            screen = self.w.desk.screen();
            screen.contains("Cab active") || screen.contains("36WEd Impuls 2")
        });
        if !screen.contains("Cab active") {
            self.w.desk.turn(1);
        }
        select_cab(&mut self.w.desk);
    }

    fn cab(&mut self) -> String {
        self.vehicle_page();
        self.power();
        let start = Instant::now();
        self.w.desk.push();
        wait("cab", Duration::from_millis(LIMIT_MS), || {
            self.w.game.first(start, CAB).is_some()
        });
        self.gone(start);
        sleep(1300);
        assert_eq!(
            self.w.game.since(start, CAB).len(),
            1,
            "one push, one change"
        );
        self.hold_and_free();
        "other cab".into()
    }

    /// The main switch from the screen, sometimes disconnected while it is pressed.
    fn pulse(&mut self) -> String {
        self.vehicle_page();
        self.w.desk.turn(2);
        let cut = self.chance(50);
        let start = Instant::now();
        self.w.desk.push();
        wait("main switch", Duration::from_millis(LIMIT_MS), || {
            self.w.game.first(start, MAIN_SWITCH).is_some()
        });
        if cut {
            self.w.app.disconnect();
        }
        self.w.game.expect(MAIN_SWITCH, 0.0, LIMIT_MS);
        assert_eq!(self.w.game.since(start, MAIN_SWITCH), [1.0, 0.0]);
        if cut {
            self.connect();
            // The game has 0 already, so wait until the lever is there too.
            self.drive(0.0);
            at_neutral(&mut self.w.desk, &self.w.app);
        }
        format!("main switch on the screen, disconnected in it: {cut}")
    }

    fn damaged(&mut self) -> String {
        let (rate, ms) = (self.between(5, 60), self.between(500, 4000));
        self.w.app.damage.store(rate as u32, Ordering::Relaxed);
        for _ in 0..ms / 100 {
            let place = self.any_place();
            self.w.desk.drive(place);
            sleep(100);
        }
        self.w.app.damage.store(0, Ordering::Relaxed);
        self.drive(0.0);
        format!("damage in one of {rate} reads for {ms} ms")
    }

    /// A Pico whose clock wraps after ten minutes, and which never starts again.
    fn new_desk(&mut self) {
        self.restarts = false;
        self.w.app.disconnect();
        self.w.desk = Desk::with_clock(u32::MAX - 10 * 60_000);
        self.w.desk.tell("gentle");
        self.w.desk.drive(0.0);
        self.w.desk.brake(0.0);
        self.w.desk.wait_levers(1);
        self.wifi = false;
        self.connect();
        self.w.game.expect(BRAKE, 0.0, 5000);
    }

    fn step(&mut self) -> String {
        let name = match self.random.below(100) {
            0..40 => {
                for _ in 0..5 {
                    let place = self.any_place();
                    self.drive(place);
                    sleep(self.between(0, 500));
                }
                "levers".into()
            }
            40..55 => {
                let step = self.random.below(6);
                self.w.desk.brake(step as f64 / 5.0);
                self.w.game.expect(BRAKE, step as f32, LIMIT_MS);
                self.press();
                format!("brake {step} and a button")
            }
            55..60 => {
                let clicks = self.random.below(8);
                self.w.desk.tell("gpio 6 0");
                sleep(150);
                self.w.desk.tell("gpio 6 1");
                self.w.game.expect(LIGHTS, 0.0, LIMIT_MS);
                sleep(150);
                self.w.desk.tell(&format!("lights {clicks}"));
                self.w.game.expect(LIGHTS, clicks as f32, LIMIT_MS);
                format!("lights {clicks}")
            }
            60..80 => self.broken(),
            80..84 => self.short_gap(),
            84..89 => self.emergency(),
            89..93 => self.cab(),
            93..96 => self.pulse(),
            _ => self.damaged(),
        };
        self.all_released();
        self.w.desk.check();
        self.w.game.report(
            "physics_output_impuls/pipe_pressure",
            self.random.below(50) as f32 / 10.0,
        );
        self.w
            .game
            .report("physics_output_impuls/shp", self.random.below(2) as f32);
        self.w.game.trim();
        name
    }
}

pub fn soak() -> String {
    let number = |name: &str| std::env::var(name).ok().and_then(|n| n.parse::<u64>().ok());
    let minutes = number("VIRTUAL_DESK_MINUTES").unwrap_or(180);
    let seed = number("VIRTUAL_DESK_SEED").unwrap_or(1).max(1);
    let mut s = Soak {
        w: world(),
        random: Random(seed),
        wifi: false,
        restarts: true,
        lever: Times::default(),
        place: Times::default(),
        button: Times::default(),
        silence: Times::default(),
        error: Times::default(),
    };
    s.w.desk.tell("gentle");
    s.w.app.learned();
    crate::trace::start();
    let start = Instant::now();
    let length = Duration::from_secs(minutes * 60);
    let (mut steps, mut minute) = (0u32, 0);
    let own = std::process::id();
    let mut life = Vec::new();
    println!("seed {seed}, {minutes} minutes");
    while start.elapsed() < length {
        // One life of the Pico for the other two thirds.
        if s.restarts && start.elapsed() > length / 3 {
            s.new_desk();
            println!(
                "{:7.1} s a new Pico, from now on without restarts",
                start.elapsed().as_secs_f32()
            );
        }
        steps += 1;
        crate::trace::add(format!("step {steps}"));
        let step = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.step()));
        let time = start.elapsed().as_secs_f32();
        match step {
            Ok(name) => println!("{time:7.1} s step {steps}: {name}"),
            Err(e) => {
                println!(
                    "{time:7.1} s step {steps} failed, lever to game: {}",
                    s.lever.report()
                );
                let held = s.w.app.state().drive_held.clone();
                println!("without power until neutral: {held:?}");
                crate::trace::print();
                std::panic::resume_unwind(e);
            }
        }
        if start.elapsed().as_secs() / 60 > minute {
            minute = start.elapsed().as_secs() / 60;
            let now = (s.w.desk.memory(), memory(own));
            if !s.restarts {
                life.push(now);
            }
            println!(
                "{time:7.1} s memory: firmware {} KB, app and test {} KB; lever to game: {}",
                now.0,
                now.1,
                s.lever.report()
            );
        }
    }
    let every = (life.len() / 8).max(1);
    let life: Vec<_> = life.iter().step_by(every).collect();
    format!(
        "{steps} steps\nlever to game, first change: {}\nlever to game, new place: {}\nbutton to game: {}\npower off after silence or a dead sensor: {}\npower off after a closed link: {}\nmemory of firmware and app with test in KB, one life, every {every} minutes: {life:?}",
        s.lever.report(),
        s.place.report(),
        s.button.report(),
        s.silence.report(),
        s.error.report(),
    )
}
