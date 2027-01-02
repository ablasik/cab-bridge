//! The home network, the own network for setting it up, and the protocol stream for `CabBridge`.

use crate::config::{Language, Layout};
use crate::desk::{Desk, Start};
use crate::platform::{Platform, RadioLink};
use crate::protocol::{self, FRAME_SIZE};
use crate::time::{Duration, Instant, Rhythm, seconds, since};
use crate::wifi::{Door, Failure, StreamDoor, WifiProblem, WifiState, WifiView, own_network, tidy};
use alloc::string::{String, ToString as _};
use core::net::Ipv4Addr;

/// `.local`, and the name a browser asks for with the password.
pub const HOST: &str = "cabbridge";
pub const SETUP_NAME: &str = "CabBridge";
pub const SETUP_ADDRESS: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 1);
pub const CABLE_ADDRESS: Ipv4Addr = Ipv4Addr::new(192, 168, 7, 1);
pub const STREAM_PORT: u16 = 7070;

type Name = heapless::Vec<u8, 32>;
type Password = heapless::String<63>;
type ShortPassword = heapless::String<12>;

/// Trying a network, no result yet.
#[derive(Debug, Clone)]
struct Attempt {
    name: Name,
    password: Password,
    tries: u8,
    began: Instant,
}

#[derive(Debug, Clone, Copy)]
struct Strength {
    rssi: i32,
    asked: Instant,
}

/// The own network of the desk.
#[derive(Debug, Clone)]
struct Setup {
    password: ShortPassword,
    /// When to leave it: the home network works.
    ends: Option<Instant>,
}

#[derive(Debug, Clone, Default)]
pub struct Wifi {
    attempt: Option<Attempt>,
    failed: Option<Failure>,
    setup: Option<Setup>,
    searched: Option<Instant>,
    tried: Option<Instant>,
    strength: Option<Strength>,
    /// The address in the home network that the name was told with.
    announced: Option<Ipv4Addr>,
}

/// The text of a network name, which need not be valid text.
fn text(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

/// A random password without letters that look alike.
fn random_password(platform: &mut impl Platform) -> ShortPassword {
    const LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let letter = |_| {
        let at = usize::try_from(platform.random()).unwrap_or(0) % LETTERS.len();
        LETTERS.get(at).copied().map_or('a', char::from)
    };
    (0..12).map(letter).collect()
}

impl<P: Platform> Desk<P> {
    fn joined(&self) -> Option<Ipv4Addr> {
        match self.platform.radio_link() {
            RadioLink::Up(address) => Some(address),
            RadioLink::Down | RadioLink::Failed(_) => None,
        }
    }

    fn try_network(&mut self, name: Name, password: Password, tries: u8) {
        let with_setup = self.wifi.setup.is_some();
        self.platform.radio_join(&name, &password, with_setup);
        self.wifi.attempt = Some(Attempt {
            name,
            password,
            tries,
            began: self.now(),
        });
    }

    /// Try a network, and store it once it works. Until then the old one stays in the settings.
    pub fn join_wifi(&mut self, name: Name, password: Password) {
        self.wifi.failed = None;
        if let Some(setup) = &mut self.wifi.setup {
            setup.ends = None;
        }
        self.try_network(name, password, 1);
    }

    fn follow_attempt(&mut self, attempt: Attempt) {
        const PATIENCE: Duration = seconds(20);
        let now = self.now();
        let problem = match self.platform.radio_link() {
            RadioLink::Up(_) => return self.keep_network(attempt),
            RadioLink::Failed(problem) => problem,
            RadioLink::Down if since(now, attempt.began) > PATIENCE => WifiProblem::NoAnswer,
            RadioLink::Down => return,
        };
        // A busy network is missed at times.
        if attempt.tries < 2 && problem != WifiProblem::WrongPassword {
            return self.try_network(attempt.name, attempt.password, attempt.tries + 1);
        }
        self.wifi.attempt = None;
        self.wifi.failed = Some(Failure {
            problem,
            name: text(&attempt.name),
        });
    }

    /// Stored only now: a wrong password never replaces a network that works.
    fn keep_network(&mut self, attempt: Attempt) {
        self.wifi.attempt = None;
        self.wifi.failed = None;
        let network = &mut self.config.network;
        if network.name != attempt.name || network.password != attempt.password {
            network.name = attempt.name;
            network.password = attempt.password;
            self.save();
        }
        let ends = self.now() + seconds(20);
        if let Some(setup) = &mut self.wifi.setup {
            setup.ends = Some(ends);
        }
    }

    fn poll_wifi(&mut self) {
        const RETRY: Duration = seconds(15);
        if self.config.network.key.is_empty() {
            // In use also when the flash refuses it: without one this would come back in every round.
            self.config.network.key = random_password(&mut self.platform);
            self.save();
        }
        // A network that is joined again is a new one, which knows no name yet. Another address has to be told too.
        let home = self.joined();
        if self.wifi.announced != home {
            self.wifi.announced = home;
            if home.is_some() {
                self.platform.radio_announce(HOST);
            }
        }
        let now = self.now();
        if let Some(attempt) = self.wifi.attempt.clone() {
            self.wifi.tried = Some(now);
            return self.follow_attempt(attempt);
        }
        if let Some(setup) = &self.wifi.setup {
            // Not in a game: after the restart the levers look for their zero.
            if setup.ends.is_some_and(|ends| ends < now) && !self.game_runs() {
                if let Some(setup) = &mut self.wifi.setup {
                    setup.ends = None;
                }
                self.restart_soon(Start::Firmware);
            }
            return;
        }
        let known = !self.config.network.name.is_empty();
        if known && home.is_some() {
            return;
        }
        let early = |tried: Instant| since(now, tried) < RETRY;
        // A search on the page and a new attempt would disturb each other.
        if self.wifi.tried.is_some_and(early) || self.searching() {
            return;
        }
        self.wifi.tried = Some(now);
        if known {
            let network = self.config.network.clone();
            self.try_network(network.name, network.password, 1);
        } else if self.config.layout == Layout::Platform {
            // Only with a screen: the password has to be shown somewhere.
            self.start_setup();
        }
    }

    /// Opens the network of the desk itself, to enter the home network from a phone. False without Wi-Fi.
    pub fn start_setup(&mut self) -> bool {
        if !P::HAS_RADIO {
            return false;
        }
        if self.wifi.setup.is_some() {
            return true;
        }
        // A new password at every start.
        let password = random_password(&mut self.platform);
        self.wifi.attempt = None;
        let open = self.platform.radio_open_setup(SETUP_NAME, &password);
        self.wifi.setup = open.then_some(Setup {
            password,
            ends: None,
        });
        open
    }

    /// The password of the own network, while it is on. The screen shows it.
    pub fn setup_password(&self) -> Option<&str> {
        self.wifi
            .setup
            .as_ref()
            .map(|setup| setup.password.as_str())
    }

    fn searching(&mut self) -> bool {
        const PATIENCE: Duration = seconds(10);
        let now = self.now();
        let recent = |began: Instant| since(now, began) < PATIENCE;
        self.wifi.searched.is_some_and(recent) && self.platform.radio_found().is_none()
    }

    /// Look for networks in range. The result is in the view some seconds later.
    pub fn search_wifi(&mut self) {
        if P::HAS_RADIO && self.wifi.attempt.is_none() && !self.searching() {
            self.wifi.searched = Some(self.now());
            self.platform.radio_search();
        }
    }

    /// False when the flash refuses it: nothing is forgotten then.
    #[must_use]
    pub fn forget_wifi(&mut self) -> bool {
        let before = self.config.clone();
        self.config.network.name.clear();
        self.config.network.password.clear();
        if !self.save_or(before) {
            return false;
        }
        self.wifi.attempt = None;
        self.wifi.failed = None;
        if self.wifi.setup.is_none() {
            self.platform.radio_leave();
        }
        true
    }

    /// Another password for the desk on Wi-Fi. Every computer then needs the cable once more.
    /// False when the flash refuses it: the old one stays.
    #[must_use]
    pub fn renew_key(&mut self) -> bool {
        let before = self.config.clone();
        self.config.network.key = random_password(&mut self.platform);
        if !self.save_or(before) {
            return false;
        }
        self.platform.stream_close();
        self.stream.door.close();
        true
    }

    /// The address in the home network, unless the desk only tries it or left it.
    pub fn home_address(&self) -> Option<Ipv4Addr> {
        let setup = self.wifi.setup.as_ref();
        // In the setup network alone the radio calls itself connected.
        let settled = setup.is_none_or(|setup| setup.ends.is_some());
        let known = !self.config.network.name.is_empty();
        let usable = self.wifi.attempt.is_none() && known && settled;
        self.joined().filter(|_| usable)
    }

    /// The radio is asked for it, so not several times a second.
    fn strength(&mut self) -> i32 {
        const KEEP: Duration = seconds(3);
        let now = self.now();
        let known = self.wifi.strength;
        let known = known.filter(|known| since(now, known.asked) <= KEEP);
        let strength = known.unwrap_or_else(|| Strength {
            rssi: self.platform.radio_strength(),
            asked: now,
        });
        self.wifi.strength = Some(strength);
        strength.rssi
    }

    /// Nothing on a board without Wi-Fi. `list` also reads the networks of the last search.
    pub fn wifi_view(&mut self, list: bool) -> Option<WifiView> {
        if !P::HAS_RADIO {
            return None;
        }
        let state = if self.wifi.attempt.is_some() {
            WifiState::Joining
        } else if let Some(address) = self.home_address() {
            WifiState::Connected {
                address: address.to_string(),
                rssi: self.strength(),
            }
        } else {
            WifiState::Off
        };
        let scanning = self.searching();
        let wanted = list && self.wifi.searched.is_some();
        let found = wanted.then(|| self.platform.radio_found()).flatten();
        let tried = self.wifi.attempt.as_ref().map(|attempt| &attempt.name);
        Some(WifiView {
            state,
            setup: self.wifi.setup.is_some(),
            scanning,
            name: text(tried.unwrap_or(&self.config.network.name)),
            failed: self.wifi.failed.clone(),
            found: tidy(found.unwrap_or_default()),
        })
    }

    /// The address, or why there is none.
    pub fn wifi_status(&mut self) -> String {
        let polish = self.config.language == Language::Polish;
        let say = |pl: &str, en: &str| String::from(if polish { pl } else { en });
        let known = !self.config.network.name.is_empty();
        let Some(view) = self.wifi_view(false) else {
            return say("brak w tej płytce", "not on this board");
        };
        match (view.state, view.failed.map(|failed| failed.problem)) {
            (WifiState::Connected { address, .. }, _) => address,
            (WifiState::Joining, _) => say("łączy się", "connecting"),
            (WifiState::Off, Some(WifiProblem::WrongPassword)) => {
                say("złe hasło", "wrong password")
            }
            (WifiState::Off, Some(WifiProblem::NotFound)) => {
                say("sieć poza zasięgiem", "network not in range")
            }
            (WifiState::Off, Some(WifiProblem::NoAnswer)) => {
                say("sieć nie odpowiada", "network does not answer")
            }
            (WifiState::Off, None) if view.setup => say("czeka na ustawienie", "waiting for setup"),
            (WifiState::Off, None) if known => say("łączy się", "connecting"),
            (WifiState::Off, None) => say("nie ustawione", "not set up"),
        }
    }

    /// Whether the page may be used from there without the password of the desk.
    pub fn trusts(&self, local: Ipv4Addr, remote: Ipv4Addr) -> bool {
        let home = self.home_address();
        let setup = self.wifi.setup.is_some();
        own_network(CABLE_ADDRESS, local, remote, home)
            || (setup && own_network(SETUP_ADDRESS, local, remote, home))
    }

    pub fn poll_network(&mut self) {
        if P::HAS_RADIO {
            self.poll_wifi();
        }
        self.tell_key();
        self.send_lines();
        self.poll_stream();
    }
}

/// Lines for `CabBridge`. Frames may be skipped, what the driver did on the screen may not. After a second it is too
/// old to be done: the link counts as lost then. All of them go, the new ones too: "start choosing", "turn" and "press"
/// belong together, and sending only part of them could choose another value than the screen showed. In their place the app
/// hears that nothing is chosen any more.
#[derive(Debug, Clone, Default)]
struct Queue {
    /// What the USB library takes at once, with room for a frame.
    text: heapless::Vec<u8, { 256 - FRAME_SIZE }>,
    /// The time of the first one.
    since: Option<Instant>,
}

impl Queue {
    const OLD: Duration = seconds(1);

    fn add(&mut self, line: &str, now: Instant) {
        if !self.takes(line, now) {
            self.stop_choosing();
        }
    }

    /// False, and nothing of it, when it does not fit.
    fn takes(&mut self, line: &str, now: Instant) -> bool {
        let fits = self.text.extend_from_slice(line.as_bytes()).is_ok();
        if fits {
            self.since.get_or_insert(now);
        }
        fits
    }

    /// Without one turn the app would be at another value than the screen showed. What was pressed before stays, and it ended
    /// its choice. Without that the app has to hear it.
    fn stop_choosing(&mut self) {
        let mut done = 0;
        let mut at = 0;
        for line in self.text.split_inclusive(|byte| *byte == b'\n') {
            at += line.len();
            if line.windows(3).any(|part| part == b",P|" || part == b",B|") {
                done = at;
            }
        }
        self.text.truncate(done);
        if done == 0 {
            let stop = protocol::line(format_args!("$E,0,B")).unwrap_or_default();
            self.text
                .extend_from_slice(stop.as_bytes())
                .unwrap_or_default();
        }
    }

    fn clear(&mut self) {
        self.text.clear();
        self.since = None;
    }

    fn expire(&mut self, open: bool, now: Instant) {
        if !open {
            self.clear();
        } else if self.since.is_some_and(|then| since(now, then) > Self::OLD) {
            self.clear();
            // Never too old, so it has no time.
            self.stop_choosing();
        }
    }
}

#[derive(Debug, Clone)]
pub struct Outbox {
    cable: Queue,
    stream: Queue,
    keys: Rhythm,
}

impl Default for Outbox {
    fn default() -> Self {
        Self {
            cable: Queue::default(),
            stream: Queue::default(),
            keys: Rhythm::new(seconds(2)),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Stream {
    door: StreamDoor,
    /// The last byte from there.
    heard: Option<Instant>,
    /// When its data last went out.
    moved: Option<Instant>,
    sent: u32,
}

impl<P: Platform> Desk<P> {
    pub fn stream_connected(&self) -> bool {
        self.stream.door.is() == Door::Open && self.platform.stream_open()
    }

    /// Send one line to `CabBridge`, wherever it is connected. It waits up to a second while the link is busy.
    pub fn send_line(&mut self, content: core::fmt::Arguments<'_>) {
        let now = self.now();
        if let Some(line) = protocol::line(content) {
            self.outbox.cable.add(&line, now);
            self.outbox.stream.add(&line, now);
        }
    }

    /// The app learns the password over the cable.
    fn tell_key(&mut self) {
        let now = self.now();
        let key = &self.config.network.key;
        if key.is_empty() || !self.platform.cable_open() || !self.outbox.keys.due(now) {
            return;
        }
        if let Some(line) = protocol::line(format_args!("$W,{key}")) {
            // It comes again, so it takes the place of nothing.
            let _sent = self.outbox.cable.takes(&line, now);
        }
    }

    /// Unanswered data must stay small: a late position is worse than a missing one.
    fn stream_busy(&self) -> bool {
        self.platform.stream_unanswered() > 8 * FRAME_SIZE
    }

    fn send_lines(&mut self) {
        let now = self.now();
        let links = self.links();
        let outbox = &mut self.outbox;
        outbox.cable.expire(links.cable, now);
        outbox.stream.expire(links.stream, now);
        // Frames fill the buffer when nobody reads: a line in the rest of it would come out much later.
        let wanted = outbox.cable.text.len() + FRAME_SIZE;
        if wanted > FRAME_SIZE && self.platform.cable_room() >= wanted {
            self.platform.cable_write(&outbox.cable.text);
            outbox.cable.clear();
        }
        if !self.outbox.stream.text.is_empty() && !self.stream_busy() {
            self.platform.stream_write(&self.outbox.stream.text);
            self.outbox.stream.clear();
        }
    }

    fn poll_stream(&mut self) {
        const LOST: Duration = seconds(3);
        let now = self.now();
        let long_ago = |then: Option<Instant>| then.is_none_or(|then| since(now, then) >= LOST);
        if self.platform.stream_waits() {
            // One CabBridge at a time: another program in the network must not take its place. One that is gone is silent.
            if self.stream_connected() && !long_ago(self.stream.heard) {
                let busy = protocol::line(format_args!("$W,busy")).unwrap_or_default();
                return self.platform.stream_refuse(busy.as_bytes());
            }
            self.platform.stream_accept();
            self.outbox.stream.clear();
            self.stream = Stream {
                moved: Some(now),
                ..Stream::default()
            };
        }
        if !self.stream_connected() {
            return;
        }
        if self.stream_busy() {
            if long_ago(self.stream.moved) {
                self.platform.stream_close();
            }
            return;
        }
        self.stream.moved = Some(now);
        let state = self.state();
        if state.frames != self.stream.sent {
            self.stream.sent = state.frames;
            self.platform.stream_write(state.frame.as_bytes());
        }
    }

    /// The next byte from `CabBridge` over the network, once it has shown the password.
    pub fn stream_byte(&mut self) -> Option<u8> {
        while let Some(byte) = self.platform.stream_read() {
            self.stream.heard = Some(self.now());
            if self.stream.door.is() == Door::Open {
                return Some(byte);
            }
            let key = &self.config.network.key;
            let answer = match self.stream.door.feed(byte, key) {
                Door::Waiting => continue,
                Door::Open => "ok",
                Door::Refused => "no",
            };
            let line = protocol::line(format_args!("$W,{answer}")).unwrap_or_default();
            self.platform.stream_write(line.as_bytes());
            if self.stream.door.is() == Door::Refused {
                self.platform.stream_close();
                return None;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_wait_for_a_second_and_go_together() {
        let at = |ms: u64| Instant::from_ticks(ms * 1000);
        let mut queue = Queue::default();
        queue.add("one\n", at(0));
        queue.add("two\n", at(900));
        queue.expire(true, at(1000));
        assert_eq!(queue.text, b"one\ntwo\n");
        queue.expire(true, at(1001));
        let stop = protocol::line(format_args!("$E,0,B")).unwrap();
        assert_eq!(queue.text, stop.as_bytes());
        queue.expire(true, at(9000));
        assert_eq!(queue.text, stop.as_bytes(), "never too old");
        queue.add("three\n", at(2000));
        queue.expire(false, at(2000));
        assert!(queue.text.is_empty(), "nobody is there");
    }

    #[test]
    fn a_full_queue_ends_the_choice_and_loses_no_single_turn() {
        let now = Instant::from_ticks(0);
        let line = |text| protocol::line(format_args!("$E,1,{text}")).unwrap();
        let fill = |queue: &mut Queue| {
            while queue.takes(&line("T,1"), now) {}
            queue.add(&line("T,1"), now);
        };
        let mut queue = Queue::default();
        queue.add(&line("E"), now);
        fill(&mut queue);
        queue.add(&line("P"), now);
        let stop = protocol::line(format_args!("$E,0,B")).unwrap();
        let sent = [stop.as_bytes(), line("P").as_bytes()].concat();
        assert_eq!(queue.text, sent.as_slice());

        // What was done before it still goes out.
        let done = ["E", "T,-2", "P"].map(line).concat();
        let mut queue = Queue::default();
        queue.add(&done, now);
        queue.add(&line("E"), now);
        fill(&mut queue);
        assert_eq!(queue.text, done.as_bytes());

        // The password waits for its next time.
        let mut queue = Queue::default();
        while queue.takes(&line("T,1"), now) {}
        let before = queue.text.clone();
        assert!(!queue.takes("$W,0123456789ab|C,0000\n", now) && queue.text == before);
    }
}
