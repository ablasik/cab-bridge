//! The whole firmware with a desk around it, on one thread and in a time of its own: minutes pass in a moment, and every run
//! is the same.

use crate::bench::{Bench, Core0, Core1, Memo, World};
use dragon_bridge_firmware::chips::find_desk;
use dragon_bridge_firmware::controls::Controls;
use dragon_bridge_firmware::desk::{Desk, Start};
use dragon_bridge_firmware::drawing::Canvas;
use dragon_bridge_firmware::http::{Ends, Received, Request, Response};
use dragon_bridge_firmware::network::CABLE_ADDRESS;
use dragon_bridge_firmware::protocol::CRC;
use dragon_bridge_firmware::station::Station;
use dragon_bridge_firmware::text::letter;
use std::net::Ipv4Addr;
use std::sync::{Arc, MutexGuard};

pub struct Whole {
    pub bench: Arc<Bench>,
    pub station: Station<Core0>,
    pub controls: Controls<Core1, Core1>,
    /// How often it has started again.
    pub restarts: usize,
    /// What the PC has read from the cable.
    pub read: Vec<u8>,
}

struct Started {
    station: Station<Core0>,
    controls: Controls<Core1, Core1>,
}

fn start(bench: &Arc<Bench>, seed: u32) -> Started {
    let mut core1 = Core1(Arc::clone(bench));
    let on_main_board = find_desk(&mut core1);
    let memo = Memo::new(&dragon_bridge_firmware::config::Config::default());
    let mut desk = Desk::new(
        Core0::new(Arc::clone(bench), memo.clone(), seed),
        on_main_board,
    );
    memo.renew(&desk.config);
    let wires = core1.clone();
    let controls = Controls::new(core1, wires, &desk.config, on_main_board);
    desk.wifi = dragon_bridge_firmware::network::Wifi::default();
    let mut station = Station::new(desk);
    if let Some(screen) = station.screen() {
        screen.canvas().follow();
    }
    Started { station, controls }
}

impl Whole {
    pub fn new(world: World) -> Self {
        let bench = Bench::quick(world);
        let Started { station, controls } = start(&bench, 1);
        Self {
            bench,
            station,
            controls,
            restarts: 0,
            read: vec![],
        }
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        self.bench.world()
    }

    /// The Pico starts again, everything around it stays.
    pub fn restart(&mut self) {
        self.restarts += 1;
        let seed = u32::try_from(self.restarts).unwrap_or(0) + 1;
        let Started { station, controls } = start(&self.bench, seed);
        self.station = station;
        self.controls = controls;
    }

    /// Both cores in turn.
    pub fn round(&mut self) {
        let memo = self.station_memo();
        for _ in 0..20 {
            self.controls.poll(&memo);
            self.bench.spin(50);
        }
        let start = self.station.poll();
        let sent: Vec<u8> = self.world().cable.outgoing.drain(..).collect();
        self.read.extend(sent);
        if start == Some(Start::Firmware) {
            self.restart();
        }
    }

    fn station_memo(&mut self) -> Memo {
        use dragon_bridge_firmware::platform::Platform as _;
        self.station.desk().platform.shared().clone()
    }

    pub fn go(&mut self, ms: u64) {
        let end = self.bench.now() + ms * 1000;
        while self.bench.now() < end {
            self.round();
        }
    }

    /// Until something is true.
    ///
    /// # Panics
    /// When it does not happen within 20 seconds of the desk.
    pub fn wait(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let end = self.bench.now() + 20_000_000;
        while !done(self) {
            assert!(self.bench.now() < end, "no {what}: {}", self.screen());
            self.round();
        }
    }

    pub fn screen(&mut self) -> String {
        let screen = self.station.screen();
        screen.map_or_else(String::new, |screen| screen_text(screen.canvas()))
    }

    /// A line of DragonBridge over the cable.
    pub fn hear(&mut self, content: &str) {
        let line = format!("{content}|C,{:04X}\n", CRC.checksum(content.as_bytes()));
        self.world().cable.incoming.extend(line.bytes());
        self.go(5);
    }

    /// What the desk sent over the cable since the last call, but not its frames.
    pub fn said(&mut self) -> Vec<String> {
        let sent = std::mem::take(&mut self.read);
        let sent = String::from_utf8_lossy(&sent).into_owned();
        let lines = sent.lines().filter(|line| !line.starts_with("$A"));
        lines.map(str::to_owned).collect()
    }

    /// Over the cable, as the page or the app asks.
    pub fn ask(&mut self, method: &str, path: &str, form: &str) -> Response {
        let length = form.len();
        let text = format!(
            "{method} {path} HTTP/1.1\r\nHost: 192.168.7.1\r\nX-DragonBridge: 1\r\nContent-Length: {length}\r\n\r\n{form}"
        );
        self.send(&text, false)
    }

    /// `home`: over the home network.
    ///
    /// # Panics
    /// When the text is no request.
    pub fn send(&mut self, text: &str, home: bool) -> Response {
        let Received::Whole(request) = Request::read(text.as_bytes()) else {
            panic!("no request: {text}");
        };
        let ends = if home {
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
        self.station.answer(&request, ends)
    }

    /// Clicks of a knob with its contacts on these pins.
    pub fn turn(&mut self, a: usize, b: usize, clicks: i32) {
        let levels = [[false, true], [false, false], [true, false], [true, true]];
        let back = [[true, false], [false, false], [false, true], [true, true]];
        for _ in 0..clicks.abs() {
            for [level_a, level_b] in if clicks > 0 { levels } else { back } {
                let mut world = self.world();
                world.pins[a] = level_a;
                world.pins[b] = level_b;
                drop(world);
                self.go(4);
            }
        }
        self.go(250);
    }

    pub fn turn_menu(&mut self, clicks: i32) {
        self.turn(2, 1, clicks);
    }

    pub fn push_menu(&mut self, ms: u64) {
        self.world().pins[11] = false;
        self.go(ms);
        self.world().pins[11] = true;
        self.go(250);
    }
}

/// The text of an answer.
pub fn body(answer: &Response) -> String {
    answer.body().concat()
}

/// What stands on the screen, each line after a `|`.
pub fn screen_text(canvas: &Canvas) -> String {
    let mut written = canvas.written().to_vec();
    written.sort_by_key(|text| [text.y, text.x]);
    let mut all = String::new();
    let mut y = None;
    for text in &written {
        if y != Some(text.y) {
            all.push('|');
            y = Some(text.y);
        }
        for letter in text.text.iter().map(|glyph| letter(*glyph)) {
            if letter != ' ' || !all.ends_with(' ') {
                all.push(letter);
            }
        }
    }
    all
}
