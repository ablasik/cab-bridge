//! The one thing that is missing before you can drive.

use std::borrow::Cow;

use cab_bridge::models::{ControllerProfile, Game, KNOB_AXIS};

use crate::controller::{Problem, Source};
use crate::i18n::{Value, format, tr};
use crate::live::View;
use cab_bridge::events::Held;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Stop,
    Connect,
    TurnOn,
    /// The lever to calibrate.
    Calibrate(usize),
    Settings,
    Vehicles,
    Service,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stop => tr("Stop"),
            Self::Connect => tr("Connect"),
            Self::TurnOn => tr("Turn on"),
            Self::Calibrate(_) => tr("Calibrate"),
            Self::Settings => tr("Settings"),
            Self::Vehicles => tr("Vehicles"),
            Self::Service => tr("Service"),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Step {
    pub text: Cow<'static, str>,
    pub action: Option<Action>,
    /// Without it you cannot drive.
    pub blocks: bool,
}

fn step(text: impl Into<Cow<'static, str>>, action: Action) -> Step {
    Step {
        action: Some(action),
        ..say(text)
    }
}

/// A step that the driver does outside the window, with no button to press.
fn say(text: impl Into<Cow<'static, str>>) -> Step {
    Step {
        text: text.into(),
        action: None,
        blocks: true,
    }
}

fn update_firmware() -> Step {
    let text = tr(
        "The desk has an older firmware than this CabBridge. Update it: Settings, Modules, Wi-Fi and updates.",
    );
    step(text, Action::Settings)
}

/// `sending` is whether the bridge talks to the game at all.
pub fn next_step(v: &View, sending: bool) -> Option<Step> {
    let problem = v.problem();
    link_step(v, problem)
        .or_else(|| match &v.profile {
            None => Some(step(tr("Choose a vehicle"), Action::Vehicles)),
            Some(profile) => desk_step(problem)
                .or_else(|| lever_step(v, profile, problem))
                .or_else(|| game_step(v, profile, sending)),
        })
        .or_else(|| {
            let remark = match problem {
                // An update settles these for good.
                Some(Problem::OldFirmware | Problem::OldApp) => remark(problem),
                _ => knob_step(v)
                    .or_else(|| second_lever(v))
                    .or_else(|| remark(problem)),
            }?;
            Some(Step {
                blocks: false,
                ..remark
            })
        })
}

/// The desk is there and sends.
fn link_step(v: &View, problem: Option<Problem>) -> Option<Step> {
    if v.reconnecting {
        Some(step(
            tr("It connects by itself once the desk is there."),
            Action::Stop,
        ))
    } else if v.opening.is_some() {
        Some(say(tr("Connecting to the desk…")))
    } else if v.port.is_none() {
        let text = tr(
            "Plug the charger into POWER and the computer into DATA. The screen of the desk lights up.",
        );
        Some(step(text, Action::Connect))
    } else if v.receiving() {
        None
    } else if v.waking() {
        Some(say(tr("The desk is connected. Waiting for its data.")))
    } else if problem == Some(Problem::OldFirmware) {
        Some(update_firmware())
    } else {
        let text =
            tr("The desk sends nothing. Unplug it and plug it in again, or choose another port.");
        Some(step(text, Action::Settings))
    }
}

/// The desk has what its levers and lamps need.
fn desk_step(problem: Option<Problem>) -> Option<Step> {
    match problem? {
        Problem::PowerBoard => Some(say(tr(
            "The power chip of the desk does not answer. Unplug the USB-C cable and plug it in again.",
        ))),
        Problem::SupplyFault => Some(step(
            tr("Check the lamp and 5 V supplies."),
            Action::Service,
        )),
        Problem::MotorFault => Some(step(tr("A lever motor reports a fault."), Action::Service)),
        Problem::WeakCharger => Some(say(tr(
            "Levers and button lamps need a USB-C charger with 20 V and 1.5 A (30 W or more).",
        ))),
        Problem::Searching => Some(say(tr(
            "A lever looks for its zero and moves by itself. Keep your hands off it for some seconds.",
        ))),
        Problem::NoSensor => Some(step(
            tr(
                "The desk gets no angle from a lever. The page of the desk names the reason under Diagnosis: Settings, Modules, Wi-Fi and updates.",
            ),
            Action::Settings,
        )),
        Problem::Calibrate(_) | Problem::Unreachable | Problem::OldFirmware | Problem::OldApp => {
            None
        }
    }
}

/// The levers give what the driver expects of them.
fn lever_step(v: &View, profile: &ControllerProfile, problem: Option<Problem>) -> Option<Step> {
    let told = v.game && v.simulator.timestamp != 0;
    let mut axes = profile.axes.iter().filter(|_| told);
    if let Some(missing) = axes.find(|a| !a.is_there(&v.simulator.gauges)) {
        let text = format(
            "The vehicle in the game has no lever '{name}'. Choose the vehicle that you drive.",
            &[Value::new("name", &missing.name)],
        );
        return Some(step(text, Action::Vehicles));
    }
    if let Some(drive) = profile.axes.first()
        && v.controller.axis(drive.index).is_none()
    {
        let action = Action::Calibrate(drive.index.into());
        return Some(step(tr("The drive lever is not calibrated yet."), action));
    }
    if v.held == Some(Held::Lever) {
        return Some(say(tr(
            "Move the drive lever to zero. After that it gives power.",
        )));
    }
    if let Some(Problem::Calibrate(lever)) = problem {
        return Some(step(
            tr("A lever is not calibrated yet."),
            Action::Calibrate(lever),
        ));
    }
    None
}

/// The game takes the controls and answers.
fn game_step(v: &View, profile: &ControllerProfile, sending: bool) -> Option<Step> {
    let shows_values = !profile.gauges.is_empty() || !profile.leds.is_empty();
    if !sending {
        Some(step(tr("Nothing is sent to the game."), Action::TurnOn))
    } else if !v.game {
        Some(say(start(&v.chosen_game)))
    } else if v.simulator.timestamp == 0 && shows_values {
        Some(say(format(
            "Connected, but the game has not sent a value yet. If this stays while you drive, another program uses port {port}, such as Mosquitto.",
            &[Value::new("port", &v.chosen_game.port.to_string())],
        )))
    } else {
        None
    }
}

/// How to start the game so that it connects.
fn start(game: &Game) -> String {
    let texts = game.texts(cab_bridge_ui::text::language());
    let own = texts.map(|t| t.start.clone()).filter(|t| !t.is_empty());
    own.unwrap_or_else(|| {
        format(
            "Start {game}. It connects once you sit in the cab.",
            &[Value::new("game", &game.name)],
        )
    })
}

/// The knob of the shunt field still has to go to zero. The drive lever works without it.
fn knob_step(v: &View) -> Option<Step> {
    (v.held == Some(Held::Knob)).then(|| {
        say(tr(
            "You can drive, but the shunt field waits. Turn its knob to zero.",
        ))
    })
}

/// The brake lever gives nothing. A small desk may have none, so this is no step before the drive. When the desk tells that it
/// has none, there is nothing to say.
fn second_lever(v: &View) -> Option<Step> {
    let lever = v.profile.as_ref()?.axes.get(1)?;
    let levers = v.config.as_ref().map(|c| &c.levers);
    let on_desk = levers.and_then(|all| all.get(usize::from(lever.index)));
    if lever.index == KNOB_AXIS
        || v.controller.axis(lever.index).is_some()
        || on_desk.is_some_and(|l| l.source == Source::Off)
    {
        return None;
    }
    let text = format(
        "You can drive, but a lever gives no position: {name}. Calibrate it.",
        &[Value::new("name", tr(&lever.name))],
    );
    Some(Step {
        action: Some(Action::Calibrate(lever.index.into())),
        ..say(text)
    })
}

/// What is not in the way of a drive.
fn remark(problem: Option<Problem>) -> Option<Step> {
    match problem? {
        Problem::Unreachable => Some(say(tr(
            "You can drive, but the desk cannot report its faults over this cable. Connect over Wi-Fi to see them.",
        ))),
        Problem::OldFirmware => Some(update_firmware()),
        Problem::OldApp => Some(say(tr(
            "You can drive, but the desk has a newer firmware than this CabBridge. Get the newer CabBridge.",
        ))),
        Problem::PowerBoard
        | Problem::SupplyFault
        | Problem::WeakCharger
        | Problem::Searching
        | Problem::NoSensor
        | Problem::Calibrate(_)
        | Problem::MotorFault => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_leads_to_the_next() {
        let mut v = View::default();
        let text = |v: &View| next_step(v, true).map(|s| s.text);
        assert_eq!(next_step(&v, true).unwrap().action, Some(Action::Connect));
        v.port = Some("COM3".into());
        assert!(text(&v).unwrap().starts_with("The desk sends nothing"));
        v.hear_a_frame();
        assert_eq!(text(&v).unwrap(), "Choose a vehicle");
        v.profile = serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).ok();
        assert!(text(&v).unwrap().contains("not calibrated"));
        v.controller.axes = vec![8192; 9];
        assert_eq!(next_step(&v, false).unwrap().action, Some(Action::TurnOn));
        assert!(text(&v).unwrap().starts_with("Start SimRail"));
        v.game = true;
        assert!(text(&v).unwrap().starts_with("Connected, but"));
        v.simulator.timestamp = 1;
        assert_eq!(text(&v), None);
        v.held = Some(Held::Lever);
        assert!(text(&v).unwrap().contains("to zero"));
        v.held = Some(Held::Knob);
        let step = next_step(&v, true).unwrap();
        assert!(
            !step.blocks && step.text.contains("shunt field"),
            "{step:?}"
        );
        // Another lever is held, because this one has no position: that comes first.
        let at = std::mem::replace(&mut v.controller.axes[0], -1);
        assert!(text(&v).unwrap().contains("not calibrated"));
        v.controller.axes[0] = at;
        // The profile is for another vehicle than the one in the game.
        let unit = include_str!("../../../profiles/maszyna-unit-desk.json");
        v.profile = serde_json::from_str(unit).ok();
        assert!(text(&v).unwrap().contains("has no lever 'Drive/Brake'"));
        assert_eq!(next_step(&v, true).unwrap().action, Some(Action::Vehicles));
        for (value, of) in [("position", 0.0), ("low", -10.0), ("high", 10.0)] {
            let topic = format!("lever/jointcontrollerset/{value}");
            v.simulator.gauges.insert(topic, of);
        }
        assert!(text(&v).unwrap().contains("to zero"));
    }

    #[test]
    fn a_fresh_connection_is_waited_for() {
        let mut v = View {
            opening: Some(std::time::Instant::now()),
            ..View::default()
        };
        let text = |v: &View| next_step(v, true).unwrap().text;
        assert_eq!(text(&v), "Connecting to the desk…");
        v.opening = None;
        v.port = Some("COM3".into());
        v.opened = Some(std::time::Instant::now());
        assert!(text(&v).starts_with("The desk is connected"));
        v.opened = None;
        assert!(text(&v).starts_with("The desk sends nothing"));
    }

    /// "Before driving" over "You can drive" would teach to look past it.
    #[test]
    fn a_remark_does_not_block() {
        assert!(remark(Some(Problem::OldApp)).is_some());
        let mut v = View {
            port: Some("COM3".into()),
            ..View::default()
        };
        v.hear_a_frame();
        v.profile = serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).ok();
        v.controller.axes = vec![8192; 9];
        (v.game, v.simulator.timestamp) = (true, 1);
        assert_eq!(next_step(&v, true), None);
        v.controller.axes[1] = -1;
        let step = next_step(&v, true).unwrap();
        assert_eq!(step.action, Some(Action::Calibrate(1)));
        assert!(
            !step.blocks && step.text.contains("Train Brake"),
            "{step:?}"
        );
        let desk = |source, version| {
            let lever = |source| crate::lever::lever(source, 4, false, 7);
            let json = format!(r#"{{"version":"{version}","layout":1,"levers":[]}}"#);
            let mut config: crate::controller::Config = serde_json::from_str(&json).unwrap();
            config.levers = vec![lever(6), lever(source)];
            Some(config)
        };
        // An update comes first: it can be settled.
        v.config = desk(7, "0.0.1");
        assert_eq!(
            next_step(&v, true),
            remark(Some(Problem::OldFirmware)).map(|s| Step { blocks: false, ..s })
        );
        assert!(second_lever(&v).is_some());
        // The desk tells that it has no such lever.
        v.config = desk(0, "0.0.1");
        assert_eq!(second_lever(&v), None);
        v.config = None;
        v.controller.axes[1] = 0;
        v.answers = crate::live::Answers::Silent;
        let step = next_step(&v, true).unwrap();
        assert!(
            !step.blocks && step.text.starts_with("You can drive"),
            "{step:?}"
        );
    }
}
