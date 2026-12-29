//! Vehicle functions on the controller's screen. The profile lists them, the controller shows them
//! and reports the knob, and the values are kept here because the game does not report inputs.
use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::telemetry::plain;
use crate::models::{ControllerProfile, ScreenControl};
use crate::mqtt::unreported;

/// What the firmware keeps (src-firmware/firmware/telemetry.h).
pub const MAX_CONTROLS: usize = 32;
/// How long a momentary function stays pressed.
pub const PULSE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScreenAction {
    /// Start choosing a value.
    Edit,
    Turn(i32),
    /// Act, or accept the chosen value.
    Press,
    Cancel,
}

/// A topic and the value to send.
pub type Send = (String, f64);

#[derive(Default)]
pub struct ScreenMenu {
    profile: String,
    /// Last option sent per control. None: not used yet, so the game's state is unknown.
    chosen: Vec<Option<usize>>,
    /// Control being edited and the option on the screen.
    editing: Option<(usize, usize)>,
    releases: Vec<(Instant, Send)>,
}

impl ScreenMenu {
    /// Start over for another profile or a new game session. A pressed function is still let go of.
    pub fn reset(&mut self) {
        *self = Self {
            releases: std::mem::take(&mut self.releases),
            ..Self::default()
        };
    }

    fn sync(&mut self, profile: &ControllerProfile) {
        let count = profile.visible_controls().count();
        if self.profile != profile.name || self.chosen.len() != count {
            self.reset();
            self.profile = profile.name.clone();
            self.chosen = vec![None; count];
        }
    }

    /// The cab and the pantographs have buttons too: show what was sent last, from either of them.
    pub fn follow_buttons(&mut self, profile: &ControllerProfile, sent: &HashMap<String, f32>) {
        self.sync(profile);
        for (control, chosen) in profile.visible_controls().zip(&mut self.chosen) {
            let topic = &control.mqtt_topic;
            if control.control_type != "momentary"
                && unreported(profile).any(|b| b.topics().any(|t| t == topic))
                && let Some(value) = sent.get(topic)
                && let Some(option) =
                    (control.options.iter()).position(|o| crate::models::to_game(o.value) == *value)
            {
                *chosen = Some(option);
            }
        }
    }

    pub fn lines(&mut self, profile: &ControllerProfile) -> Vec<String> {
        self.sync(profile);
        let controls = profile.visible_controls().take(MAX_CONTROLS);
        controls
            .enumerate()
            .map(|(i, c)| {
                let shown = match self.editing {
                    Some((slot, option)) if slot == i => Some(option),
                    _ => self.chosen[i],
                };
                let value = match shown.and_then(|o| c.options.get(o)) {
                    _ if c.control_type == "momentary" => "",
                    Some(option) => &option.label,
                    None => "?",
                };
                let kind = if c.control_type == "choice" { 'e' } else { 'p' };
                let confirm = u8::from(c.confirm);
                let label = plain(&c.label);
                format!("$M,{i},{kind},{confirm},{},{label}", plain(value))
            })
            .collect()
    }

    pub fn handle(
        &mut self,
        slot: usize,
        action: ScreenAction,
        profile: &ControllerProfile,
        now: Instant,
    ) -> Option<Send> {
        self.sync(profile);
        let control = profile.visible_controls().nth(slot)?;
        let last = control.options.len().checked_sub(1)?;
        let editing = self.editing.filter(|(s, _)| *s == slot).map(|(_, o)| o);
        match action {
            ScreenAction::Edit => self.editing = Some((slot, self.chosen[slot].unwrap_or(0))),
            ScreenAction::Turn(steps) => {
                let from = editing? as i64;
                let to = (from + i64::from(steps)).clamp(0, last as i64);
                self.editing = Some((slot, usize::try_from(to).unwrap_or(0)));
            }
            ScreenAction::Cancel => self.editing = None,
            ScreenAction::Press => {
                let option = match control.control_type.as_str() {
                    "choice" => editing?,
                    // From an unknown state the first press switches on.
                    "toggle" => usize::from(self.chosen[slot] != Some(1)),
                    _ => 1,
                };
                self.editing = None;
                if control.control_type == "momentary" {
                    let released = value(control, 0)?;
                    self.releases.push((now + PULSE, released));
                } else {
                    self.chosen[slot] = Some(option);
                }
                return value(control, option);
            }
        }
        None
    }

    /// Momentary functions whose time is up.
    pub fn take_releases(&mut self, now: Instant) -> Vec<Send> {
        let due = self.releases.extract_if(.., |(at, _)| now >= *at);
        due.map(|(_, send)| send).collect()
    }
}

fn value(control: &ScreenControl, option: usize) -> Option<Send> {
    let option = control.options.get(option)?;
    Some((control.mqtt_topic.clone(), option.value))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut press = || m.handle(0, ScreenAction::Press, &p, now).unwrap().1;
        assert_eq!([press(), press(), press()], [1.0, -1.0, 1.0]);
        assert_eq!(m.lines(&p)[0], "$M,0,p,0,On,Heating");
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
    fn a_hidden_function_has_no_slot() {
        let (mut m, mut p, now) = (ScreenMenu::default(), profile(), Instant::now());
        p.screen_controls[0].hidden = true;
        assert_eq!(m.lines(&p), ["$M,0,p,1,,Decouple", "$M,1,e,0,?,Wiper"]);
        let sent = m.handle(0, ScreenAction::Press, &p, now);
        assert_eq!(sent, Some(("a/Decouple".into(), 1.0)));
    }

    #[test]
    fn momentary_is_released_after_the_pulse() {
        let (mut m, p, now) = (ScreenMenu::default(), profile(), Instant::now());
        assert_eq!(m.lines(&p)[1], "$M,1,p,1,,Decouple");
        let sent = m.handle(1, ScreenAction::Press, &p, now);
        assert_eq!(sent, Some(("a/Decouple".into(), 1.0)));
        assert!(m.take_releases(now).is_empty());
        assert_eq!(m.take_releases(now + PULSE), [("a/Decouple".into(), 0.0)]);
        assert!(m.take_releases(now + PULSE).is_empty());
    }

    #[test]
    fn choice_sends_only_what_was_accepted() {
        let (mut m, p, now) = (ScreenMenu::default(), profile(), Instant::now());
        let mut act = |a| m.handle(2, a, &p, now);
        assert_eq!(act(ScreenAction::Press), None);
        act(ScreenAction::Edit);
        assert_eq!(act(ScreenAction::Turn(9)), None);
        act(ScreenAction::Turn(-1));
        assert_eq!(act(ScreenAction::Press), Some(("a/Wiper".into(), 2.0)));
        act(ScreenAction::Edit);
        act(ScreenAction::Turn(1));
        assert_eq!(act(ScreenAction::Cancel), None);
        assert_eq!(m.lines(&p)[2], "$M,2,e,0,Slow,Wiper");
        assert_eq!(m.handle(7, ScreenAction::Press, &p, now), None);
    }
}
