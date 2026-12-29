//! The words of the window for what went wrong in the bridge. A new error does not compile without them.

use dragon_bridge::error::{Doubt, Error, Fault, Item, Refusal};

use crate::i18n::{format, tr};

/// Without the cause, which is in the diagnostics.
pub fn text(error: &Error) -> String {
    match error {
        Error::NotConnected => tr("Controller not connected").into(),
        Error::Ports(_) => tr("The serial ports cannot be read").into(),
        Error::NoPort(port) => format("Port {port} not found", &[("port", port)]),
        Error::Open { port, .. } => format(
            "Failed to open {port}. Another program may be using it, such as the Arduino IDE.",
            &[("port", port)],
        ),
        Error::Dtr { port, .. } => format("Failed to set DTR on {port}", &[("port", port)]),
        Error::Reader(_) => tr("The computer cannot read the controller now").into(),
        Error::NotReconnected(_) => tr("Reconnection failed. Connect manually.").into(),
        Error::NeedsCable => tr(
            "Connect the desk to this computer with the DATA cable once. After that Wi-Fi works.",
        )
        .into(),
        Error::OldFirmware => tr(
            "The desk has an older firmware than this DragonBridge. Connect it with the DATA cable and update it.",
        )
        .into(),
        Error::Busy => tr("Another computer is connected to the desk.").into(),
        Error::NotOnWifi(_) => tr("Controller not found on Wi-Fi").into(),
        Error::WifiSilent(_) => tr("Controller does not answer on Wi-Fi").into(),
        Error::Unreachable(_) => tr("Controller settings are not reachable").into(),
        Error::Answer(_) => tr("The controller gave an odd answer").into(),
        Error::Refused(refusal) => refused(refusal),
        Error::InvalidCurve => tr("Invalid curve").into(),
        Error::NotJson => tr("Choose a JSON file").into(),
        Error::NoActiveProfile => tr("No active profile").into(),
        Error::NoProfile(name) => format("Profile '{name}' not found", &[("name", name)]),
        Error::ProfileExists(name) => {
            format("A profile named '{name}' already exists", &[("name", name)])
        }
        Error::Bundled => tr("A bundled profile cannot be deleted").into(),
        Error::Faulty(faults) => {
            let faults: Vec<_> = faults.iter().map(fault).collect();
            faults.join("; ")
        }
        Error::Read { path, .. } => format(
            "Failed to read {path}",
            &[("path", &path.display().to_string())],
        ),
        Error::Parse { path, .. } => {
            format("Error in {path}", &[("path", &path.display().to_string())])
        }
        Error::Save(_) => tr("Failed to save").into(),
        Error::Delete(_) => tr("Failed to delete").into(),
        Error::Export(_) => tr("Export failed").into(),
        Error::SaveSettings(_) => tr("Failed to save the settings").into(),
    }
}

fn refused(refusal: &Refusal) -> String {
    let text = match refusal {
        Refusal::GameRuns => tr("Close the game first: this changes what the lever does."),
        Refusal::Changed | Refusal::Stale => {
            tr("The settings of the desk have just changed. Try again.")
        }
        Refusal::DriveNotReady => tr("The drive of the lever is not ready"),
        Refusal::UnknownLever | Refusal::WrongLever => {
            tr("The desk cannot do that with this lever")
        }
        Refusal::InvalidCurve => tr("Invalid curve"),
        Refusal::NoLampTest => tr("The lamps cannot be tested now"),
        Refusal::NoManualNeutral => tr("This lever does not use a manual neutral point."),
        Refusal::MissingStops => tr("Store both end stops before neutral."),
        Refusal::NeutralAtStop => tr("Neutral is too close to an end stop."),
        Refusal::Travel => tr("Check the sensor and store both hard stops again."),
        Refusal::SensorSilent => tr("The lever sensor does not answer"),
        Refusal::NeutralZone => tr("The neutral zone is 0 to 15 %"),
        Refusal::EmergencyZone => tr("The emergency brake zone is 0 to 25 %"),
        Refusal::Other(text) => text,
    };
    text.into()
}

pub fn fault(fault: &Fault) -> String {
    match fault {
        Fault::NoName => tr("Profile name is required").into(),
        Fault::NoLocomotive => tr("Locomotive required").into(),
        Fault::Empty => tr("Profile must have at least 1 axis or button").into(),
        Fault::TooMany { item, most, found } => {
            let values = [("max", &*most.to_string()), ("n", &found.to_string())];
            match item {
                Item::Axis => format("Max {max} axes allowed, found {n}", &values),
                Item::Button => format("Max {max} buttons allowed, found {n}", &values),
                Item::Led => format("Max {max} LEDs allowed, found {n}", &values),
                Item::Gauge => format("Max {max} gauges allowed, found {n}", &values),
                Item::ScreenControl => {
                    format("Max {max} screen controls allowed, found {n}", &values)
                }
            }
        }
        Fault::Unnamed { item, number } => {
            let values = [("n", &*number.to_string())];
            match item {
                Item::Axis => format("Axis {n} needs a name", &values),
                Item::Button => format("Button {n} needs a name", &values),
                Item::Led => format("LED {n} needs a name", &values),
                Item::Gauge => format("Gauge {n} needs a name", &values),
                Item::ScreenControl => format("Screen control {n} needs a name", &values),
            }
        }
        Fault::SameIndex { item, index } => {
            let values = [("n", &*index.to_string())];
            match item {
                Item::Button => format("Duplicate button index: {n}", &values),
                _ => format("Duplicate axis index: {n}", &values),
            }
        }
        Fault::HighIndex { item, name, most } => {
            let values = [("name", &**name), ("max", &most.to_string())];
            match item {
                Item::Button => format("Button '{name}' needs an index below {max}", &values),
                Item::Led => format("LED '{name}' needs an index below {max}", &values),
                _ => format("Axis '{name}' needs an index below {max}", &values),
            }
        }
        Fault::SameTopic(topic) => format("Duplicate axis topic: {topic}", &[("topic", topic)]),
        Fault::NeutralOutside(name) => format(
            "Axis '{name}' has its neutral position outside the travel",
            &[("name", name)],
        ),
        Fault::StepValues(name) => format(
            "Axis '{name}' needs one stepValue for each label",
            &[("name", name)],
        ),
        Fault::Thresholds(topic) => format(
            "Conflicting LED thresholds for {topic}",
            &[("topic", topic)],
        ),
        Fault::Threshold(name) => format(
            "LED '{name}' needs a threshold from 0 to 1",
            &[("name", name)],
        ),
        Fault::NoSuchButton(name) => format(
            "LED '{name}' is in a button that does not exist",
            &[("name", name)],
        ),
        Fault::Decimals(name) => format(
            "Gauge '{name}' can have 4 decimals at most",
            &[("name", name)],
        ),
        Fault::Options {
            name,
            kind,
            options,
        } => format(
            "Screen control '{name}' is not valid: type '{type}' with {n} options",
            &[
                ("name", name),
                ("type", &kind.to_string()),
                ("n", &options.to_string()),
            ],
        ),
        Fault::LongName { name, most } => format(
            "The name '{name}' is longer than {max} letters",
            &[("name", name), ("max", &most.to_string())],
        ),
    }
}

pub fn doubt(doubt: &Doubt) -> String {
    match doubt {
        Doubt::NoStepLabels(name) => {
            format("Stepped axis '{name}' has no stepLabels", &[("name", name)])
        }
        Doubt::NoTopic(name) => format("'{name}' has no MQTT topic", &[("name", name)]),
        Doubt::BareTopic { name, topic } => format(
            "'{name}' needs a full MQTT topic (category/field), found '{topic}'",
            &[("name", name), ("topic", topic)],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_is_told_in_the_language_of_the_window_without_its_cause() {
        crate::i18n::install();
        let _polish = dragon_bridge_ui::text::scope("pl");
        let silent = Error::WifiSilent(std::io::Error::other("no data"));
        assert_eq!(text(&silent), "Kontroler nie odpowiada przez Wi-Fi");
        let faults = vec![
            Fault::HighIndex {
                item: Item::Axis,
                name: "{max}".into(),
                most: 8,
            },
            Fault::Unnamed {
                item: Item::Led,
                number: 3,
            },
        ];
        assert_eq!(
            text(&Error::Faulty(faults)),
            "Oś „{max}” musi mieć indeks mniejszy niż 8; Lampka 3 musi mieć nazwę"
        );
    }
}
