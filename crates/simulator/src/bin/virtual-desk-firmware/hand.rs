//! What the driver and the test do, one line each.

use crate::{Now, Task, Visit, say};
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use cab_bridge_firmware::haptic::Temperature;
use cab_bridge_firmware::hardware::LampPower;
use cab_bridge_firmware::http::Ends;
use cab_bridge_firmware::module::{ModuleId, Side};
use cab_bridge_firmware::network::CABLE_ADDRESS;
use cab_bridge_firmware::sound::level;
use cab_bridge_simulator::bench::World;
use std::io::BufRead as _;
use std::net::Ipv4Addr;
use std::str::FromStr;
use std::sync::mpsc::Sender;
use std::time::Duration;

const MENU: [usize; 2] = [2, 1];
const LIGHTS: [usize; 2] = [9, 8];

pub fn listen(now: &Now, tasks: &Sender<Task>) {
    let watched = now.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(100));
            assert!(!watched.hangs(), "watchdog");
        }
    });
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        obey(&line, now, tasks);
    }
    // The test is gone.
    std::process::exit(0);
}

/// The words after the command.
struct Words<'a>(std::str::SplitWhitespace<'a>);

impl Words<'_> {
    fn next<T: FromStr>(&mut self) -> T {
        let word = self.0.next().and_then(|word| word.parse().ok());
        word.expect("a complete command")
    }

    fn on(&mut self) -> bool {
        self.next::<u8>() != 0
    }

    fn module(&mut self) -> ModuleId {
        let number: usize = self.next();
        let id = ModuleId::ALL.into_iter().find(|id| place(*id) == number);
        id.expect("a place for a module")
    }
}

/// The number of a place, with room for four modules on each side.
const fn place(id: ModuleId) -> usize {
    id.side as usize * 4 + id.place as usize
}

fn obey(line: &str, now: &Now, tasks: &Sender<Task>) {
    let mut words = Words(line.split_whitespace());
    let what: String = words.next();
    let task = match what.as_str() {
        "menu" => return turn(now, MENU, words.next()),
        "lights" => return turn(now, LIGHTS, words.next()),
        "push" => return push(now, words.next()),
        "gentle" => {
            now.be_gentle();
            return;
        }
        "restart" => Task::Restart,
        "screen" => Task::Screen,
        "stall" => Task::Stall(words.next()),
        "ask" => {
            let path: String = words.next();
            let form = words.0.next().unwrap_or_default();
            Task::Answer(Box::new(visit(&path, form)))
        }
        _ => {
            let bench = now.bench();
            let mut world = bench.world();
            if let Some(answer) = tell(&mut world, &what) {
                drop(world);
                return say(&answer);
            }
            return change(&mut world, &what, &mut words);
        }
    };
    tasks.send(task).expect("core 0 works");
}

/// "@host" is the name a browser asked for. "@foreign" marks a form of another site, which cannot add our header.
/// "@home" marks a visit over the home network. "@key" and "@login" hold what the visitor says to be let in with.
fn visit(path: &str, form: &str) -> Visit {
    const READ: [&str; 7] = [
        "/",
        "/page",
        "/live",
        "/diagnosis",
        "/wifi",
        "/api/config",
        "/api/state",
    ];
    let given = |name: &str| {
        let pairs = form.split('&').filter_map(|pair| pair.split_once('='));
        pairs
            .into_iter()
            .find(|pair| pair.0 == name)
            .map(|pair| pair.1)
    };
    let fields: Vec<&str> = form.split('&').filter(|f| !f.starts_with('@')).collect();
    let fields = fields.join("&");
    let method = if READ.contains(&path) { "GET" } else { "POST" };
    let host = given("@host").unwrap_or("192.168.7.1");
    let mut text = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n",
        fields.len()
    );
    if given("@foreign").is_none() {
        text += "X-CabBridge: 1\r\n";
    }
    if let Some(key) = given("@key") {
        text.extend(["X-CabBridge-Key: ", key, "\r\n"]);
    }
    if let Some(login) = given("@login") {
        let login = BASE64_STANDARD.encode(login);
        text.extend(["Authorization: Basic ", &login, "\r\n"]);
    }
    text += "\r\n";
    text += &fields;
    let ends = if given("@home").is_some() {
        Ends {
            local: Ipv4Addr::LOCALHOST,
            remote: Ipv4Addr::new(127, 0, 0, 2),
        }
    } else {
        Ends {
            local: CABLE_ADDRESS,
            remote: Ipv4Addr::new(192, 168, 7, 2),
        }
    };
    Visit { text, ends }
}

/// Keep a pin at its level for so many looks of core 1. A busy computer can keep that thread waiting longer than a click
/// takes, which nothing on the Pico does, so a time would not do.
fn hold(now: &Now, pin: usize, looks: u32) {
    let seen = || now.bench().world().looks.get(pin).copied().unwrap_or(0);
    let start = seen();
    while seen().wrapping_sub(start) < looks {
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn set(now: &Now, pin: usize, high: bool) {
    let bench = now.bench();
    if let Some(level) = bench.world().pins.get_mut(pin) {
        *level = high;
    }
}

fn turn(now: &Now, [a, b]: [usize; 2], clicks: i32) {
    let (first, second) = if clicks > 0 { (a, b) } else { (b, a) };
    for _ in 0..clicks.abs() {
        for (pin, high) in [
            (first, false),
            (second, false),
            (first, true),
            (second, true),
        ] {
            set(now, pin, high);
            hold(now, b, 4);
        }
    }
    say("hand");
}

fn push(now: &Now, pin: usize) {
    for high in [false, true] {
        set(now, pin, high);
        // The debounce takes 20.
        hold(now, pin, 60);
    }
    say("hand");
}

/// What the test asks about the desk.
fn tell(world: &mut World, what: &str) -> Option<String> {
    match what {
        "lamps" => {
            let power = match world.lamp_power {
                LampPower::Off => 0,
                LampPower::Full => 1,
                // The game can light a lamp at any time, so 2 is dim and not dark.
                LampPower::Dim => 2,
            };
            let mut modules = [0; 8];
            for id in ModuleId::ALL {
                if let Some(lamps) = modules.get_mut(place(id)) {
                    *lamps = world.ribbons.chip(id).lamps;
                }
            }
            let modules = modules.map(|lamps| format!("{lamps:x}")).join(" ");
            Some(format!("lamps {power} {:04x} {modules}", world.chips.lit()))
        }
        "force" => {
            // Whether each lever drives, and the current it asks for in mA.
            let force = |side| {
                let chip = world
                    .ribbons
                    .chip(ModuleId::new(side, ModuleId::LEFT_FIRST.place));
                let current = chip.asked.abs() * 1000.0;
                if chip.drives() { current.floor() } else { -1.0 }
            };
            let [left, right] = [Side::Left, Side::Right].map(force);
            Some(format!("force {left} {right}"))
        }
        "buzzer" => {
            let sound = world.tone.filter(|tone| tone.volume.get() > 0).map(|tone| {
                let on = level(1000, tone.volume);
                format!("buzzer {} {on}", tone.hz)
            });
            Some(sound.unwrap_or_else(|| "buzzer 0 0".into()))
        }
        _ => None,
    }
}

fn change(world: &mut World, what: &str, words: &mut Words<'_>) {
    match what {
        "angle" => {
            let hand = world.hand(words.module());
            hand.degrees = words.next::<f64>() / 100.0;
        }
        "module" => {
            let id = words.module();
            world.ribbons.plug(id, words.on());
        }
        "ribbon" => {
            let side = if words.on() { Side::Right } else { Side::Left };
            world.ribbons.cut(side, !words.on());
        }
        "buttons" => world.chips.panel.there = words.on(),
        // Its motor is shorted.
        "motor" => {
            let chip = world.ribbons.chip(words.module());
            chip.damage.shorted = !words.on();
        }
        "heat" => {
            let chip = world.ribbons.chip(words.module());
            chip.temperature = if words.on() {
                i32::from(Temperature::STOP.0) + 50
            } else {
                13_216
            };
        }
        "contact" => {
            let hand = world.hand(words.module());
            let bit: u8 = words.next();
            hand.contacts = hand.contacts & !(1 << bit) | u8::from(words.on()) << bit;
        }
        "panel" => {
            let contact = words.next();
            world.press(contact, words.on());
        }
        "gpio" => {
            let pin: usize = words.next();
            let level = world.pins.get_mut(pin).expect("a pin");
            *level = words.on();
        }
        "pot" => {
            let pot: usize = words.next();
            let place = world.pots.get_mut(pot).expect("a potentiometer");
            *place = words.next();
        }
        "vbus" => world.vbus = words.next(),
        "short" => world.chips.damage.lamps_shorted = words.on(),
        "weak-five" => world.chips.damage.weak_five = words.on(),
        "bus" => world.chips.hangs = !words.on(),
        "wifi" => world.radio.on = words.on(),
        "usb" => world.unplugged = !words.on(),
        other => panic!("unknown command: {other}"),
    }
}
