//! Vehicle functions on the controller's screen. The profile lists them, the controller shows them
//! and reports the knob, and the values are kept here because the game does not report inputs.
use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use super::protocol::ScreenEvent;
use super::telemetry::plain;
use crate::models::{ControlType, ControllerProfile, ScreenControl, same_value, to_game};
use crate::mqtt::unreported;

/// What the firmware keeps (crates/firmware/src/telemetry.rs).
pub const MAX_CONTROLS: usize = 32;
/// How long a momentary function stays pressed.
pub const PULSE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenAction {
    /// Start choosing a value.
    Edit,
    Turn(i32),
    /// Act, or accept the chosen value.
    Press,
    Cancel,
}

/// A value for the game.
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub topic: String,
    pub value: f64,
}

/// The option on the screen while a control is being changed.
#[derive(Clone, Copy)]
struct Editing {
    slot: usize,
    option: usize,
}

/// Lets go of a momentary function.
struct Release {
    at: Instant,
    /// The id of its game: another one does not know the topic.
    game: String,
    command: Command,
}

/// A control and the releases before it was pressed.
struct Before {
    slot: usize,
    chosen: Option<usize>,
    releases: usize,
}

#[derive(Default)]
pub struct ScreenMenu {
    profile: String,
    /// Last option sent per control. None: not used yet, so the game's state is unknown.
    chosen: Vec<Option<usize>>,
    /// How many options each control has in this vehicle.
    offered: Vec<usize>,
    editing: Option<Editing>,
    releases: Vec<Release>,
    /// What the last press changed.
    before: Option<Before>,
}

impl ScreenMenu {
    /// Start over for another profile or a new game session. A pressed function is still let go of.
    pub fn reset(&mut self) {
        *self = Self {
            releases: std::mem::take(&mut self.releases),
            ..Self::default()
        };
    }

    /// Turns may be missing, so the value is not the one on the screen of the desk any more.
    pub const fn stop_choosing(&mut self) {
        self.editing = None;
    }

    fn sync(&mut self, profile: &ControllerProfile) {
        let count = profile.visible_controls().count();
        if self.profile != profile.name || self.chosen.len() != count {
            self.reset();
            self.profile.clone_from(&profile.name);
            self.chosen = vec![None; count];
            let controls = profile.visible_controls();
            self.offered = controls.map(|c| c.options.len()).collect();
        }
    }

    /// The cab, the pantographs and the cruise control have buttons too: show what was sent last, from either of them.
    pub fn follow_buttons(&mut self, profile: &ControllerProfile, sent: &HashMap<String, f32>) {
        self.sync(profile);
        for (control, chosen) in profile.visible_controls().zip(&mut self.chosen) {
            let topic = &control.mqtt_topic;
            if control.control_type != ControlType::Momentary
                && unreported(profile).any(|b| b.topics().any(|t| t == topic))
                && let Some(value) = sent.get(topic)
                && let Some(option) = (control.options.iter())
                    .position(|o| same_value(to_game(o.value).into(), (*value).into()))
            {
                *chosen = Some(option);
            }
        }
    }

    /// Power that was refused or taken away again is not shown: the control is off. `given` has the topics with power from here.
    pub fn follow_power(&mut self, profile: &ControllerProfile, given: &BTreeSet<String>) {
        self.sync(profile);
        for (control, chosen) in profile.visible_controls().zip(&mut self.chosen) {
            let topic = &control.mqtt_topic;
            let Some(off) = profile.power_off(topic) else {
                continue;
            };
            let option = chosen.and_then(|o| control.options.get(o));
            if option.is_some_and(|o| profile.has_power(topic, to_game(o.value)))
                && !given.contains(topic)
            {
                *chosen = (control.options.iter()).position(|o| same_value(o.value, off));
            }
        }
    }

    /// Another vehicle can have fewer positions. One that it does not have is not shown: nobody knows where it stands.
    pub fn follow_range(&mut self, profile: &ControllerProfile, values: &HashMap<String, f64>) {
        self.sync(profile);
        let controls = profile.visible_controls();
        self.offered = controls.map(|c| c.offered(values)).collect();
        for (chosen, offered) in self.chosen.iter_mut().zip(&self.offered) {
            *chosen = chosen.filter(|option| option < offered);
        }
        if let Some(editing) = &mut self.editing
            && let Some(offered) = self.offered.get(editing.slot)
        {
            editing.option = editing.option.min(offered.saturating_sub(1));
        }
    }

    pub fn lines(&mut self, profile: &ControllerProfile) -> Vec<String> {
        self.sync(profile);
        let controls = profile.visible_controls().take(MAX_CONTROLS);
        controls
            // The count matches the controls: `sync` saw to it.
            .zip(&self.chosen)
            .enumerate()
            .map(|(i, (c, chosen))| {
                let shown = match self.editing {
                    Some(editing) if editing.slot == i => Some(editing.option),
                    _ => *chosen,
                };
                let value = match shown.and_then(|o| c.options.get(o)) {
                    _ if c.control_type == ControlType::Momentary => "",
                    Some(option) => &option.label,
                    None => "?",
                };
                let kind = if c.control_type == ControlType::Choice {
                    'e'
                } else {
                    'p'
                };
                let confirm = u8::from(c.confirm);
                let label = plain(&c.label);
                format!("$M,{i},{kind},{confirm},{},{label}", plain(value))
            })
            .collect()
    }

    pub fn handle(
        &mut self,
        event: ScreenEvent,
        profile: &ControllerProfile,
        now: Instant,
    ) -> Option<Command> {
        self.sync(profile);
        let ScreenEvent { slot, action } = event;
        let control = profile.visible_controls().nth(slot)?;
        let last = self.offered.get(slot)?.checked_sub(1)?;
        let editing = self.editing.filter(|e| e.slot == slot).map(|e| e.option);
        match action {
            ScreenAction::Edit => {
                let option = self.chosen.get(slot).copied().flatten().unwrap_or(0);
                self.editing = Some(Editing { slot, option });
            }
            ScreenAction::Turn(steps) => {
                let steps = isize::try_from(steps).unwrap_or_default();
                let option = editing?.saturating_add_signed(steps).min(last);
                self.editing = Some(Editing { slot, option });
            }
            ScreenAction::Cancel => self.editing = None,
            ScreenAction::Press => {
                let option = match control.control_type {
                    ControlType::Choice => editing?,
                    // From an unknown state the first press switches on.
                    ControlType::Toggle => usize::from(self.chosen.get(slot) != Some(&Some(1))),
                    ControlType::Momentary => 1,
                };
                self.editing = None;
                self.before = Some(Before {
                    slot,
                    chosen: self.chosen.get(slot).copied().flatten(),
                    releases: self.releases.len(),
                });
                if control.control_type == ControlType::Momentary {
                    let release = Release {
                        at: now + PULSE,
                        game: profile.game.clone(),
                        command: command(control, 0)?,
                    };
                    self.releases.push(release);
                } else if let Some(chosen) = self.chosen.get_mut(slot) {
                    *chosen = Some(option);
                }
                return command(control, option);
            }
        }
        None
    }

    /// The game did not get the last press: it counts as never done.
    pub fn refused(&mut self) {
        let Some(before) = self.before.take() else {
            return;
        };
        self.releases.truncate(before.releases);
        if let Some(chosen) = self.chosen.get_mut(before.slot) {
            *chosen = before.chosen;
        }
    }

    /// What lets go of the last press, when that function does not stay on.
    pub fn last_release(&self) -> Option<f64> {
        let release = self.releases.get(self.before.as_ref()?.releases)?;
        Some(release.command.value)
    }

    /// Momentary functions whose time is up, in the game that runs.
    pub fn take_releases(&mut self, now: Instant, game: &str) -> Vec<Command> {
        let due = self.releases.extract_if(.., |release| now >= release.at);
        let due = due.filter(|release| release.game == game);
        due.map(|release| release.command).collect()
    }
}

fn command(control: &ScreenControl, option: usize) -> Option<Command> {
    let option = control.options.get(option)?;
    Some(Command {
        topic: control.mqtt_topic.clone(),
        value: option.value,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(topic: &str, value: f64) -> Command {
        Command {
            topic: topic.into(),
            value,
        }
    }

    fn event(slot: usize, action: ScreenAction) -> ScreenEvent {
        ScreenEvent { slot, action }
    }

    fn profile() -> ControllerProfile {
        let control = |label: &str, kind: &str, options: &[(&str, f64)]| {
            let options: Vec<_> = options
                .iter()
                .map(|(l, v)| serde_json::json!({"label": l, "value": v}))
                .collect();
            serde_json::json!({"label": label, "type": kind, "mqttTopic": format!("a/{label}"),
                "options": options, "confirm": kind == "momentary"})
        };
        serde_json::from_value(serde_json::json!({"name": "t", "screenControls": [
            control("Heating", "toggle", &[("Off", -1.0), ("On", 1.0)]),
            control("Decouple", "momentary", &[("", 0.0), ("", 1.0)]),
            control("Wiper", "choice", &[("Off", 0.0), ("Slow", 2.0), ("Fast", 1.0)]),
        ]}))
        .unwrap()
    }

    #[test]
    fn toggle_switches_and_shows_its_state() {
        let (mut m, p, now) = (ScreenMenu::default(), profile(), Instant::now());
        assert_eq!(m.lines(&p)[0], "$M,0,p,0,?,Heating");
        let mut press = || {
            m.handle(event(0, ScreenAction::Press), &p, now)
                .unwrap()
                .value
        };
        assert_eq!([press(), press(), press()], [1.0, -1.0, 1.0]);
        assert_eq!(m.lines(&p)[0], "$M,0,p,0,On,Heating");
    }

    #[test]
    fn the_cruise_control_shows_what_its_button_sent() {
        let json = include_str!("../../../../profiles/ed250-desk.json");
        let p: ControllerProfile = serde_json::from_str(json).unwrap();
        let label = "Cruise control";
        let slot = p.visible_controls().position(|c| c.label == label).unwrap();
        let topic = p.visible_controls().nth(slot).unwrap().mqtt_topic.clone();
        let mut m = ScreenMenu::default();
        for (value, option) in [(2.0, 2), (0.0, 0)] {
            m.follow_buttons(&p, &HashMap::from([(topic.clone(), value)]));
            assert_eq!(m.chosen[slot], Some(option));
        }
    }

    #[test]
    fn the_cab_shows_what_its_button_sent() {
        let (mut m, mut p) = (ScreenMenu::default(), profile());
        p.screen_controls[0].mqtt_topic = "a/active_cab".into();
        let button = serde_json::json!({"index": 38, "name": "Cab", "type": "Switch",
            "mqttTopic": "a/active_cab", "valueOff": -1.0, "valueOn": 1.0});
        p.buttons.push(serde_json::from_value(button).unwrap());
        for (value, shown) in [(1.0, "On"), (-1.0, "Off")] {
            m.follow_buttons(&p, &HashMap::from([("a/active_cab".into(), value)]));
            assert_eq!(m.lines(&p)[0], format!("$M,0,p,0,{shown},Heating"));
        }
    }

    #[test]
    fn power_that_was_taken_away_is_shown_as_off() {
        let json = include_str!("../../../../profiles/dragon2-desk.json");
        let p: ControllerProfile = serde_json::from_str(json).unwrap();
        let cruise = |c: &&ScreenControl| c.label == "Cruise control";
        let topic = p.visible_controls().find(cruise).unwrap();
        let topic = topic.mqtt_topic.clone();
        let slot = p.visible_controls().position(|c| cruise(&c)).unwrap();
        let (mut m, now) = (ScreenMenu::default(), Instant::now());
        m.handle(event(slot, ScreenAction::Edit), &p, now);
        m.handle(event(slot, ScreenAction::Turn(6)), &p, now);
        let sent = m.handle(event(slot, ScreenAction::Press), &p, now);
        assert_eq!(sent, Some(send(&topic, 60.0)));
        for (given, shown) in [(BTreeSet::from([topic]), "50%"), (BTreeSet::new(), "Off")] {
            m.follow_power(&p, &given);
            let line = m.lines(&p)[slot].clone();
            assert!(
                line.ends_with(&format!(",{shown},Cruise control")),
                "{line}"
            );
        }
    }

    /// The shunt field of `MaSzyna`: another vehicle has fewer positions, or none.
    #[test]
    fn a_choice_ends_at_the_highest_position_of_the_vehicle() {
        let json = include_str!("../../../../profiles/maszyna-eu07-desk.json");
        let p: ControllerProfile = serde_json::from_str(json).unwrap();
        let shunt = |c: &ScreenControl| c.label == "Shunt field";
        let slot = p.visible_controls().position(shunt).unwrap();
        let topic = "command/secondcontrollerset";
        let told = |high: Option<f64>| {
            let high = high.map(|high| ("lever/secondcontrollerset/high".to_owned(), high));
            HashMap::from_iter(high)
        };
        let (mut m, now) = (ScreenMenu::default(), Instant::now());
        for (high, highest) in [
            (Some(4.0), 4.0),
            (Some(9.0), 6.0),
            (Some(0.0), 0.0),
            (None, 0.0),
        ] {
            m.follow_range(&p, &told(high));
            m.handle(event(slot, ScreenAction::Edit), &p, now);
            m.handle(event(slot, ScreenAction::Turn(99)), &p, now);
            let sent = m.handle(event(slot, ScreenAction::Press), &p, now);
            assert_eq!(sent, Some(send(topic, highest)), "{high:?}");
        }

        // The vehicle changes after a choice, and again while the driver chooses.
        let shown = |m: &mut ScreenMenu| m.lines(&p)[slot].split(',').nth(4).map(str::to_owned);
        m.follow_range(&p, &told(Some(4.0)));
        m.handle(event(slot, ScreenAction::Edit), &p, now);
        m.handle(event(slot, ScreenAction::Turn(4)), &p, now);
        m.handle(event(slot, ScreenAction::Press), &p, now);
        assert_eq!(shown(&mut m).as_deref(), Some("4"));
        m.follow_range(&p, &told(Some(2.0)));
        assert_eq!(shown(&mut m).as_deref(), Some("?"));
        m.handle(event(slot, ScreenAction::Edit), &p, now);
        m.handle(event(slot, ScreenAction::Turn(2)), &p, now);
        m.follow_range(&p, &told(Some(1.0)));
        assert_eq!(shown(&mut m).as_deref(), Some("1"));
        let sent = m.handle(event(slot, ScreenAction::Press), &p, now);
        assert_eq!(sent, Some(send(topic, 1.0)));
    }

    #[test]
    fn a_hidden_function_has_no_slot() {
        let (mut m, mut p, now) = (ScreenMenu::default(), profile(), Instant::now());
        p.screen_controls[0].hidden = true;
        assert_eq!(m.lines(&p), ["$M,0,p,1,,Decouple", "$M,1,e,0,?,Wiper"]);
        let sent = m.handle(event(0, ScreenAction::Press), &p, now);
        assert_eq!(sent, Some(send("a/Decouple", 1.0)));
    }

    #[test]
    fn momentary_is_released_after_the_pulse() {
        let (mut m, p, now) = (ScreenMenu::default(), profile(), Instant::now());
        assert_eq!(m.lines(&p)[1], "$M,1,p,1,,Decouple");
        let sent = m.handle(event(1, ScreenAction::Press), &p, now);
        assert_eq!(sent, Some(send("a/Decouple", 1.0)));
        assert_eq!(m.take_releases(now, "simrail"), []);
        assert_eq!(
            m.take_releases(now + PULSE, "simrail"),
            [send("a/Decouple", 0.0)]
        );
        assert_eq!(m.take_releases(now + PULSE, "simrail"), []);
    }

    /// The game was changed within the pulse.
    #[test]
    fn another_game_gets_no_release_of_the_old_one() {
        let (mut m, p, now) = (ScreenMenu::default(), profile(), Instant::now());
        assert!(m.handle(event(1, ScreenAction::Press), &p, now).is_some());
        assert_eq!(m.take_releases(now + PULSE, "other"), []);
        assert_eq!(m.take_releases(now + PULSE, "simrail"), []);
    }

    #[test]
    fn choice_sends_only_what_was_accepted() {
        let (mut m, p, now) = (ScreenMenu::default(), profile(), Instant::now());
        let mut act = |a| m.handle(event(2, a), &p, now);
        assert_eq!(act(ScreenAction::Press), None);
        act(ScreenAction::Edit);
        assert_eq!(act(ScreenAction::Turn(9)), None);
        act(ScreenAction::Turn(-1));
        assert_eq!(act(ScreenAction::Press), Some(send("a/Wiper", 2.0)));
        act(ScreenAction::Edit);
        act(ScreenAction::Turn(1));
        assert_eq!(act(ScreenAction::Cancel), None);
        assert_eq!(m.lines(&p)[2], "$M,2,e,0,Slow,Wiper");
        assert_eq!(m.handle(event(7, ScreenAction::Press), &p, now), None);
    }
}
