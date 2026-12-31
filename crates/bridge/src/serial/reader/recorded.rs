//! What the app sends to the game, for every vehicle and in every situation that the safety rules know, against the files in
//! `tests/sent`. A difference is a change for the driver. When it is wanted, write the files again and look at the diff:
//! `RECORD=1 cargo test -p cab-bridge --lib recorded`
use super::*;
use crate::models::controller_profile::tests::{BUNDLED, reported_levers};
use crate::models::{
    AxisMapping, ButtonType, ControlType, ControllerProfile, LampRole, SIMRAIL, ScreenControl,
    to_game,
};
use rumqttc::{Client, Connection, MqttOptions, Request};
use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

thread_local! {
    static START: Instant = Instant::now();
    /// The time goes on only where the test says so.
    static PASSED: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

struct Unplugged;
impl Read for Unplugged {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::TimedOut.into())
    }
}
impl Write for Unplugged {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Where the lever gives no power.
fn rest(axis: &AxisMapping) -> i32 {
    let at = |raw: &i32| to_game(axis.output_value(f64::from(*raw) / f64::from(AXIS_MAX)));
    let safe = |raw: &i32| axis.power_off().is_none() || !axis.has_power(at(raw));
    [8192, 0, AXIS_MAX].into_iter().find(safe).unwrap()
}

/// Where it gives the most, None when it never gives any.
fn power(axis: &AxisMapping) -> Option<i32> {
    let at = |raw: &i32| to_game(axis.output_value(f64::from(*raw) / f64::from(AXIS_MAX)));
    axis.power_off()?;
    [AXIS_MAX, 0].into_iter().find(|r| axis.has_power(at(r)))
}

struct Desk {
    profile: ControllerProfile,
    reader: SerialReader,
    app: Bridge,
    game: Connection,
    levers: [i32; 9],
    buttons: u64,
    names: Names,
    sent: String,
}

impl Desk {
    fn new(profile: &ControllerProfile, names: &Names) -> Self {
        let (client, game) = Client::new(MqttOptions::new("test", "localhost", 1), 1024);
        let mut state = AppState {
            active_profile: Some(profile.clone()),
            mqtt_client: Some(client),
            ..Default::default()
        };
        state.simulator_state.gauges = reported_levers(profile);
        let axes = state.active_profile.iter_mut().flat_map(|p| &mut p.axes);
        for axis in axes {
            axis.fit(&state.simulator_state.gauges);
        }
        let app = Bridge::new(state);
        let mut reader = SerialReader::new(Box::new(Unplugged), app.clone(), Arc::default());
        reader.now = || START.with(|start| *start) + PASSED.get();
        let mut desk = Self {
            profile: profile.clone(),
            reader,
            app,
            game,
            levers: [-1; 9],
            buttons: 0,
            names: names.clone(),
            sent: String::new(),
        };
        desk.at_rest();
        desk
    }

    fn at_rest(&mut self) {
        for axis in &self.profile.axes {
            self.levers[usize::from(axis.index)] = rest(axis);
        }
    }

    fn in_power(&mut self) {
        for axis in &self.profile.axes {
            if let Some(raw) = power(axis) {
                self.levers[usize::from(axis.index)] = raw;
            }
        }
    }

    fn scene(&mut self, title: &str) {
        write!(self.sent, "\n## {title}\n").unwrap();
        self.at_rest();
        self.buttons = 0;
        let mut s = self.app.lock();
        s.mqtt_sent.clear();
        s.sent_releases.clear();
        drop(s);
        self.connect();
        self.taken();
    }

    fn connect(&self) {
        mqtt::connected(&mut self.app.lock());
        self.hold_the_resend();
    }

    /// The levers go out again a second after a change of the cab. Here only when `later` says so.
    fn hold_the_resend(&self) {
        let mut s = self.app.lock();
        if s.resend_levers.is_some() {
            s.resend_levers = Some(Instant::now() + Duration::from_secs(3600));
        }
    }

    fn later(&self) {
        PASSED.set(PASSED.get() + Duration::from_secs(1));
        let mut s = self.app.lock();
        if s.resend_levers.is_some() {
            s.resend_levers = Some(Instant::now());
        }
    }

    /// What went out since the last look.
    fn taken(&mut self) -> Vec<String> {
        self.game.eventloop.clean();
        let requests = self.game.eventloop.pending.drain(..);
        requests
            .map(|request| {
                let Request::Publish(message) = request else {
                    panic!("{request:?}");
                };
                let value = f32::from_le_bytes(message.payload[..].try_into().unwrap());
                format!("{} {value}", real(&self.names, &message.topic))
            })
            .collect()
    }

    fn note(&mut self, what: &str) {
        self.hold_the_resend();
        let sent = self.taken();
        let sent = if sent.is_empty() {
            "nothing".to_owned()
        } else {
            sent.join(", ")
        };
        writeln!(self.sent, "{what}: {sent}").unwrap();
    }

    fn line(&mut self, line: &str) {
        let line = protocol::with_checksum(line);
        self.reader.process_bytes(line.as_bytes(), Age::Fresh);
    }

    fn frame(&mut self, what: &str) {
        let levers = self.levers.map(|l| l.to_string()).join(",");
        self.line(&format!("$A,{levers}|B,{:016X}", self.buttons));
        self.note(what);
    }

    fn silence(&mut self) {
        self.reader.silence(&AtomicBool::new(false));
        self.note("the desk goes silent");
    }

    /// From held to driving again.
    fn drive_again(&mut self) {
        self.in_power();
        self.frame("levers in power");
        self.at_rest();
        self.frame("levers at rest");
        self.in_power();
        self.frame("levers in power");
    }

    fn pressed(&self, which: impl Fn(&crate::models::ButtonMapping) -> bool) -> u64 {
        let buttons = self.profile.buttons.iter().filter(|b| which(b));
        buttons.fold(0, |all, b| all | 1 << b.index)
    }

    fn levers(&mut self) {
        self.scene("every place of every lever");
        self.frame("levers at rest");
        for axis in self.profile.axes.clone() {
            let steps = i32::try_from(axis.step_labels.len()).unwrap();
            let steps = if steps > 1 { steps - 1 } else { 8 };
            let mut places: Vec<_> = (0..=steps).map(|i| i * AXIS_MAX / steps).collect();
            places.extend([8191, 8192]);
            places.sort_unstable();
            places.dedup();
            for raw in places {
                self.levers[usize::from(axis.index)] = raw;
                self.frame(&format!("{} at {raw}", axis.name));
            }
            self.levers[usize::from(axis.index)] = rest(&axis);
            self.frame(&format!("{} at rest", axis.name));
        }
    }

    fn all_buttons(&mut self) {
        self.scene("every button, twice");
        self.frame("levers at rest");
        for button in self.profile.buttons.clone() {
            for _ in 0..2 {
                self.buttons = 1 << button.index;
                self.frame(&format!("{} {} pressed", button.index, button.name));
                self.buttons = 0;
                self.frame("let go");
            }
        }
        self.buttons = self.pressed(|_| true);
        self.frame("all pressed at once");
        self.buttons = 0;
        self.frame("let go");
    }

    fn screen(&mut self) {
        self.scene("every function on the screen");
        self.frame("levers at rest");
        self.every_function();
        for button in self.profile.buttons.clone() {
            if button.button_type == ButtonType::Switch {
                self.buttons = 1 << button.index;
                self.frame(&format!("then the button {}", button.name));
                self.buttons = 0;
                self.frame("let go");
            }
        }
        self.scene("the last choice of every function, then silence");
        self.frame("levers at rest");
        let controls: Vec<_> = self.profile.visible_controls().cloned().collect();
        for (slot, control) in controls.iter().enumerate() {
            if control.control_type == ControlType::Choice
                && !self.profile.is_cab(&control.mqtt_topic)
            {
                self.choose(slot, control, control.options.len() - 1);
            }
        }
        self.silence();
        self.scene("the screen while the power is held");
        self.in_power();
        self.frame("levers in power");
        self.every_function();
        self.silence();
    }

    fn every_function(&mut self) {
        let controls: Vec<_> = self.profile.visible_controls().cloned().collect();
        for (slot, control) in controls.iter().enumerate() {
            if control.control_type != ControlType::Choice {
                for _ in 0..2 {
                    self.line(&format!("$E,{slot},P"));
                    self.note(&format!("{} pressed", control.label));
                    self.later();
                    self.frame("a second later");
                }
                continue;
            }
            for at in 0..control.options.len() {
                self.choose(slot, control, at);
            }
            self.later();
            self.frame("a second later");
        }
    }

    fn choose(&mut self, slot: usize, control: &ScreenControl, option: usize) {
        self.line(&format!("$E,{slot},E"));
        self.line(&format!("$E,{slot},T,-99"));
        self.line(&format!("$E,{slot},T,{option}"));
        self.line(&format!("$E,{slot},P"));
        let label = &control.options[option].label;
        self.note(&format!("{} {label}", control.label));
    }

    fn safety(&mut self) {
        let emergency = self.pressed(|b| b.name == "Emergency Stop");
        let momentary = self.pressed(|b| b.button_type == ButtonType::Momentary);

        self.scene("connected in power");
        self.in_power();
        self.buttons = emergency;
        self.frame("levers in power, emergency brake pressed");
        self.buttons = 0;
        self.frame("let go");
        self.later();
        self.frame("a second later");
        self.drive_again();
        self.buttons = emergency;
        self.frame("emergency brake pressed");
        self.buttons = 0;
        self.frame("let go");

        self.scene("the cab is changed in power");
        self.frame("levers at rest");
        self.in_power();
        self.frame("levers in power");
        self.buttons = self.pressed(|b| b.topics().any(|t| self.profile.is_cab(t)));
        self.frame("cab button pressed");
        self.buttons = 0;
        self.frame("let go");
        self.later();
        self.frame("a second later");
        self.drive_again();

        self.scene("the desk goes silent in power");
        self.frame("levers at rest");
        self.in_power();
        self.buttons = momentary;
        self.frame("levers in power, all momentary buttons pressed");
        self.silence();
        self.buttons = 0;
        self.drive_again();

        self.scene("the game connects again in power");
        self.frame("levers at rest");
        self.in_power();
        self.buttons = momentary & !emergency;
        self.frame("levers in power, all momentary buttons but the brake pressed");
        self.connect();
        self.buttons = 0;
        self.frame("connected again, all let go");
        self.later();
        self.frame("a second later");
        self.drive_again();

        self.scene("the levers disappear in power");
        self.frame("levers at rest");
        self.in_power();
        self.frame("levers in power");
        self.levers = [-1; 9];
        self.frame("no levers");
        self.buttons = emergency;
        self.frame("emergency brake pressed");
        self.buttons = 0;
        self.frame("let go");
        self.drive_again();
    }
}

/// The names of the topics that a disguised profile has in place of the real ones.
type Names = HashMap<String, String>;

/// A vehicle to record, and what its topics are called in the files.
struct Subject {
    profile: ControllerProfile,
    names: Names,
}

/// The same vehicle in a game with other names. Only the roles say what its controls are.
fn disguised(mut profile: ControllerProfile) -> Subject {
    let mut topics: Vec<&mut String> = Vec::new();
    topics.extend(profile.axes.iter_mut().map(|a| &mut a.mqtt_topic));
    for button in &mut profile.buttons {
        topics.extend([&mut button.mqtt_topic, &mut button.extra.state_topic]);
        topics.push(&mut button.extra.off_topic);
        topics.extend(&mut button.extra.also);
    }
    topics.extend(profile.leds.iter_mut().map(|l| &mut l.mqtt_topic));
    topics.extend(profile.gauges.iter_mut().map(|g| &mut g.mqtt_topic));
    let controls = profile.screen_controls.iter_mut();
    topics.extend(controls.map(|c| &mut c.mqtt_topic));
    let mut other = HashMap::new();
    for topic in topics.into_iter().filter(|t| !t.is_empty()) {
        let next = format!("other/{}", other.len());
        let name = other.entry(topic.clone()).or_insert(next);
        topic.clone_from(name);
    }
    let names = other.into_iter().map(|(real, name)| (name, real));
    Subject {
        profile,
        names: names.collect(),
    }
}

/// Everything that is recorded for a vehicle.
fn messages(profile: &ControllerProfile, names: &Names) -> String {
    let mut desk = Desk::new(profile, names);
    desk.levers();
    desk.all_buttons();
    desk.screen();
    desk.safety();
    let warnings = [LampRole::Shp, LampRole::Alerter].map(|role| {
        let lamp = profile.leds.iter().find(|l| l.is(role));
        lamp.map_or("none", |l| real(names, &l.mqtt_topic))
    });
    let warnings = warnings.join(", ");
    format!(
        "# {}\nThe buzzer sounds for: {warnings}\n{}",
        profile.name, desk.sent
    )
}

fn real<'a>(names: &'a Names, topic: &'a str) -> &'a str {
    names.get(topic).map_or(topic, String::as_str)
}

/// The first line that is not as it was recorded.
fn difference(path: &Path, sent: &str) -> Option<String> {
    let before = std::fs::read_to_string(path).unwrap_or_default();
    let mut lines = before.lines().zip(sent.lines()).enumerate();
    if let Some((at, (before, now))) = lines.find(|(_, (before, now))| before != now) {
        let (path, line) = (path.display(), at + 1);
        return Some(format!(
            "{path}:{line}\n  before: {before}\n  now:    {now}"
        ));
    }
    let same = before.lines().count() == sent.lines().count();
    (!same).then(|| format!("{}: another number of lines", path.display()))
}

fn compare(subject: impl Fn(ControllerProfile) -> Subject, record: bool) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sent");
    let mut different = Vec::new();
    for json in BUNDLED {
        let Subject { profile, names } = subject(serde_json::from_str(json).unwrap());
        let sent = messages(&profile, &names);
        let path = folder.join(format!("{}.txt", profile.name));
        if record {
            std::fs::write(&path, &sent).unwrap();
        }
        different.extend(difference(&path, &sent));
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

fn real_names(profile: ControllerProfile) -> Subject {
    let names = Names::new();
    Subject { profile, names }
}

#[test]
fn the_game_gets_the_recorded_messages() {
    let record = std::env::var_os("RECORD").is_some();
    compare(real_names, record);
}

/// The safety rules know what a control is from its role, never from its name in SimRail.
#[test]
fn a_game_with_other_names_gets_the_same_messages() {
    compare(disguised, false);
}

/// These lamps only the desk sees, so the files do not have them.
#[test]
fn the_desk_lights_the_same_buttons_by_itself_in_a_game_with_other_names() {
    for json in BUNDLED {
        let profile: ControllerProfile = serde_json::from_str(json).unwrap();
        let lit =
            |p: &ControllerProfile| -> Vec<u8> { mqtt::unreported(p).map(|b| b.index).collect() };
        let other = disguised(profile.clone()).profile;
        assert_eq!(lit(&other), lit(&profile), "{}", profile.name);
    }
}

/// Profiles that players made before the roles.
#[test]
fn a_simrail_profile_without_roles_gets_the_same_messages() {
    let without = |mut profile: ControllerProfile| {
        if profile.game != SIMRAIL {
            return real_names(profile);
        }
        profile.axes.iter_mut().for_each(|a| a.role = None);
        profile.buttons.iter_mut().for_each(|b| b.extra.role = None);
        profile.leds.iter_mut().for_each(|l| l.role = None);
        let controls = profile.screen_controls.iter_mut();
        controls.for_each(|c| c.role = None);
        real_names(profile)
    };
    compare(without, false);
}
