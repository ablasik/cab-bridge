//! The one thing that is missing before you can drive.

use crate::controller::Problem;
use crate::i18n::tr;
use crate::live::View;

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
    pub text: &'static str,
    pub action: Option<Action>,
}

/// `sending` is whether the bridge talks to the game at all.
pub fn next_step(v: &View, sending: bool) -> Option<Step> {
    let step = |text, action| Some(Step { text, action });
    let say = |text| step(text, None);
    let old_firmware = tr(
        "The desk has an older firmware than this DragonBridge. Update it: Settings, Modules, Wi-Fi and updates.",
    );
    let problem = v.problem();
    if v.reconnecting {
        return step(tr("Looking for the desk again."), Some(Action::Stop));
    }
    if v.port.is_none() {
        return step(
            tr(
                "Plug the charger into POWER and the computer into DATA. The screen of the desk lights up.",
            ),
            Some(Action::Connect),
        );
    }
    if !v.receiving() {
        let text = match problem {
            Some(Problem::OldFirmware) => old_firmware,
            _ => tr(
                "The desk sends nothing. Unplug it and plug it in again, or choose another port.",
            ),
        };
        return step(text, Some(Action::Settings));
    }
    let Some(profile) = &v.profile else {
        return step(tr("Choose a vehicle"), Some(Action::Vehicles));
    };
    match problem {
        Some(Problem::PowerBoard) => {
            return say(tr(
                "The power chip of the desk does not answer. Unplug the USB-C cable and plug it in again.",
            ));
        }
        Some(Problem::SupplyFault) => {
            return step(
                tr("Check the lamp and 5 V supplies."),
                Some(Action::Service),
            );
        }
        Some(Problem::MotorFault) => {
            return step(tr("A drive reports a fault."), Some(Action::Service));
        }
        Some(Problem::WeakCharger) => {
            return say(tr(
                "Levers and button lamps need a USB-C charger with 20 V and 1.5 A (30 W or more).",
            ));
        }
        Some(Problem::Searching) => {
            return say(tr(
                "A lever looks for its zero and moves by itself. Keep your hands off it for some seconds.",
            ));
        }
        Some(Problem::NoSensor) => {
            return say(tr(
                "The desk gets no angle from a lever. Its settings page names the reason under Diagnosis.",
            ));
        }
        _ => {}
    }
    if v.drive_held {
        return say(tr(
            "Move the drive lever to zero. After that it gives power.",
        ));
    }
    let position = |index: u8| {
        v.controller
            .axes
            .get(usize::from(index))
            .copied()
            .unwrap_or(-1)
    };
    if let Some(drive) = profile
        .axes
        .first()
        .filter(|drive| position(drive.index) < 0)
    {
        return step(
            tr("The drive lever is not calibrated yet."),
            Some(Action::Calibrate(drive.index.into())),
        );
    }
    if let Some(Problem::Calibrate(lever)) = problem {
        return step(
            tr("A lever is not calibrated yet."),
            Some(Action::Calibrate(lever)),
        );
    }
    if !sending {
        return step(tr("Nothing is sent to the game."), Some(Action::TurnOn));
    }
    if !v.game {
        return say(tr(
            "Start SimRail and turn on External input in its control options. It connects once you sit in the cab. Turned on during a ride, it works from the next session.",
        ));
    }
    if v.simulator.timestamp == 0 && !(profile.gauges.is_empty() && profile.leds.is_empty()) {
        return say(tr(
            "Connected, but the game has not sent a value yet. If this stays while you drive, another program uses port 1883, such as Mosquitto.",
        ));
    }
    match problem {
        Some(Problem::Unreachable) => say(tr(
            "You can drive, but the desk cannot report its faults here. Windows 10 has no driver for its USB network: connect over Wi-Fi to see them.",
        )),
        Some(Problem::OldFirmware) => step(old_firmware, Some(Action::Settings)),
        Some(Problem::OldApp) => say(tr(
            "You can drive, but the desk has a newer firmware than this DragonBridge. Get the newer DragonBridge.",
        )),
        _ => None,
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
        assert_eq!(text(&v), Some("Choose a vehicle"));
        v.profile = serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).ok();
        assert!(text(&v).unwrap().contains("not calibrated"));
        v.controller.axes = vec![8192; 9];
        assert_eq!(next_step(&v, false).unwrap().action, Some(Action::TurnOn));
        assert!(text(&v).unwrap().starts_with("Start SimRail"));
        v.game = true;
        assert!(text(&v).unwrap().starts_with("Connected, but"));
        v.simulator.timestamp = 1;
        assert_eq!(text(&v), None);
        v.drive_held = true;
        assert!(text(&v).unwrap().contains("to zero"));
    }
}
