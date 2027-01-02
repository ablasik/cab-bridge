//! The words of the window for what went wrong in the bridge. A new error does not compile without them.

use crate::i18n::Value;
use cab_bridge::error::{BridgeError, Doubt, Fault, Item, Refusal};

use crate::i18n::{format, tr};

/// Without the cause, which is in the diagnostics.
pub fn text(error: &BridgeError) -> String {
    match error {
        BridgeError::NotConnected => tr("Controller not connected").into(),
        BridgeError::Ports(_) => tr("The serial ports cannot be read").into(),
        BridgeError::NoPort(port) => format("Port {port} not found", &[Value::new("port", port)]),
        BridgeError::Open { port, .. } => format(
            "Failed to open {port}. Another program may be using it, such as a serial monitor.",
            &[Value::new("port", port)],
        ),
        BridgeError::Dtr { port, .. } => format("Failed to set DTR on {port}", &[Value::new("port", port)]),
        BridgeError::Reader(_) => tr("The computer cannot read the controller now").into(),
        BridgeError::NotReconnected(_) => tr("Reconnection failed. Connect manually.").into(),
        BridgeError::NeedsCable => tr(
            "Connect the desk to this computer with the DATA cable once. After that Wi-Fi works.",
        )
        .into(),
        BridgeError::OldFirmware => tr(
            "The desk has an older firmware than this CabBridge. Connect it with the DATA cable and update it.",
        )
        .into(),
        BridgeError::Busy => tr("Another computer is connected to the desk.").into(),
        BridgeError::NotOnWifi(_) => tr("Controller not found on Wi-Fi").into(),
        BridgeError::WifiSilent(_) => tr("Controller does not answer on Wi-Fi").into(),
        BridgeError::Unreachable(_) => tr("Controller settings are not reachable").into(),
        BridgeError::Answer(_) => tr("The desk gave an odd answer. Unplug it, plug it in again and check its firmware.").into(),
        BridgeError::Refused(refusal) => refused(refusal),
        BridgeError::InvalidCurve => tr("Invalid curve").into(),
        BridgeError::NotJson => tr("Choose a JSON file").into(),
        BridgeError::NoActiveProfile => tr("No active vehicle").into(),
        BridgeError::NoProfile(name) => format("There is no vehicle '{name}'", &[Value::new("name", name)]),
        BridgeError::ProfileExists(name) => {
            format("A vehicle named '{name}' already exists", &[Value::new("name", name)])
        }
        BridgeError::NoGame(id) => format("Game '{id}' not found", &[Value::new("id", id)]),
        BridgeError::OtherGame(name) => {
            format("The vehicle '{name}' belongs to another game", &[Value::new("name", name)])
        }
        BridgeError::Bundled => tr("A vehicle that comes with CabBridge cannot be deleted").into(),
        BridgeError::Faulty(faults) => {
            let faults: Vec<_> = faults.iter().map(fault).collect();
            faults.join("; ")
        }
        BridgeError::Read { path, .. } => format(
            "Failed to read {path}",
            &[Value::new("path", &path.display().to_string())],
        ),
        BridgeError::Parse { path, .. } => {
            format("Error in {path}", &[Value::new("path", &path.display().to_string())])
        }
        BridgeError::DamagedVehicle { path, .. } => format(
            "Your vehicle in {path} cannot be read and is not used. Repair the file or delete it.",
            &[Value::new("path", &path.display().to_string())],
        ),
        BridgeError::Save(_) => tr("Failed to save. Check the free space and whether you may write to the folder.").into(),
        BridgeError::Delete(_) => tr("Failed to delete. Another program may have the file open.").into(),
        BridgeError::Export(_) => tr("Export failed. Choose another folder or check the free space.").into(),
        BridgeError::SaveSettings(_) => tr("Failed to save the settings. Check the free space on the disk.").into(),
    }
}

fn refused(refusal: &Refusal) -> String {
    let text = match refusal {
        Refusal::GameRuns => tr("Close the game first: this changes what the lever does."),
        Refusal::Changed | Refusal::Stale => {
            tr("The settings of the desk have just changed. Try again.")
        }
        Refusal::DriveNotReady => tr("The motor of the lever is not ready"),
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
        Refusal::NotStored => tr("The settings could not be stored. Try again."),
        Refusal::Other(text) => text,
    };
    text.into()
}

pub fn fault(fault: &Fault) -> String {
    match fault {
        Fault::NoName => tr("The vehicle needs a name").into(),
        Fault::NoLocomotive => tr("Locomotive required").into(),
        Fault::Empty => tr("The vehicle needs at least 1 lever or button").into(),
        Fault::TooMany { item, most, found } => too_many(*item, *most, *found),
        Fault::Unnamed { item, number } => unnamed(*item, *number),
        Fault::SameIndex { item, index } => same_index(*item, *index),
        Fault::HighIndex { item, name, most } => high_index(*item, name, *most),
        Fault::SameTopic(topic) => format(
            "Two levers have the same topic: {topic}",
            &[Value::new("topic", topic)],
        ),
        Fault::NoZero(name) => format(
            "Lever '{name}' gives power, so it needs its neutral position",
            &[Value::new("name", name)],
        ),
        Fault::NeverZero(name) => format(
            "Lever '{name}' never reaches 0: enter its value without power under Neutral, or correct the range",
            &[Value::new("name", name)],
        ),
        Fault::NeutralOutside(name) => format(
            "Lever '{name}' has its neutral position outside the travel",
            &[Value::new("name", name)],
        ),
        Fault::StepValues(name) => format(
            "Lever '{name}' needs one value for each position name",
            &[Value::new("name", name)],
        ),
        Fault::Unordered(name) => format(
            "The values of '{name}' need to go up, because the vehicle tells the highest one",
            &[Value::new("name", name)],
        ),
        Fault::NoSpan(name) => format(
            "'{name}' needs a minimum below its maximum",
            &[Value::new("name", name)],
        ),
        Fault::Wildcard(topic) => format(
            "A topic must not contain + or #: {topic}",
            &[Value::new("topic", topic)],
        ),
        Fault::Thresholds(topic) => format(
            "Conflicting LED thresholds for {topic}",
            &[Value::new("topic", topic)],
        ),
        Fault::Threshold(name) => format(
            "LED '{name}' needs a threshold from 0 to 1",
            &[Value::new("name", name)],
        ),
        Fault::NoSuchButton(name) => format(
            "LED '{name}' is in a button that does not exist",
            &[Value::new("name", name)],
        ),
        Fault::Decimals(name) => format(
            "Gauge '{name}' can have 4 decimals at most",
            &[Value::new("name", name)],
        ),
        Fault::Options {
            name,
            kind,
            options,
        } => format(
            "Screen control '{name}' is not valid: type '{type}' with {n} options",
            &[
                Value::new("name", name),
                Value::new("type", &kind.to_string()),
                Value::new("n", &options.to_string()),
            ],
        ),
        Fault::LongName { name, most } => format(
            "The name '{name}' is longer than {max} letters",
            &[
                Value::new("name", name),
                Value::new("max", &most.to_string()),
            ],
        ),
    }
}

fn too_many(item: Item, most: usize, found: usize) -> String {
    let (most, found) = (most.to_string(), found.to_string());
    let values = [Value::new("max", &most), Value::new("n", &found)];
    match item {
        Item::Axis => format("Max {max} levers allowed, found {n}", &values),
        Item::Button => format("Max {max} buttons allowed, found {n}", &values),
        Item::Led => format("Max {max} LEDs allowed, found {n}", &values),
        Item::Gauge => format("Max {max} gauges allowed, found {n}", &values),
        Item::ScreenControl => format("Max {max} screen controls allowed, found {n}", &values),
    }
}

fn unnamed(item: Item, number: usize) -> String {
    let number = number.to_string();
    let values = [Value::new("n", &number)];
    match item {
        Item::Axis => format("Lever {n} needs a name", &values),
        Item::Button => format("Button {n} needs a name", &values),
        Item::Led => format("LED {n} needs a name", &values),
        Item::Gauge => format("Gauge {n} needs a name", &values),
        Item::ScreenControl => format("Screen control {n} needs a name", &values),
    }
}

fn same_index(item: Item, index: u8) -> String {
    let index = index.to_string();
    let values = [Value::new("n", &index)];
    match item {
        Item::Button => format("Duplicate button index: {n}", &values),
        Item::Axis | Item::Led | Item::Gauge | Item::ScreenControl => {
            format("Two levers have the index {n}", &values)
        }
    }
}

fn high_index(item: Item, name: &str, most: usize) -> String {
    let most = most.to_string();
    let values = [Value::new("name", name), Value::new("max", &most)];
    match item {
        Item::Button => format("Button '{name}' needs an index below {max}", &values),
        Item::Led => format("LED '{name}' needs an index below {max}", &values),
        Item::Axis | Item::Gauge | Item::ScreenControl => {
            format("Lever '{name}' needs an index below {max}", &values)
        }
    }
}

pub fn doubt(doubt: &Doubt) -> String {
    match doubt {
        Doubt::NoStepLabels(name) => format(
            "Lever '{name}' has steps, but no position names",
            &[Value::new("name", name)],
        ),
        Doubt::NoDrive => {
            tr("No lever has a neutral position for the power, so nothing holds it back").into()
        }
        Doubt::PowerInTheMiddle(name) => format(
            "Lever '{name}' gives power in the middle of its travel: if it rests there, enter the value without power under Neutral",
            &[Value::new("name", name)],
        ),
        Doubt::SameLamp(index) => format(
            "Two lamps have the index {n}: a button gets both",
            &[Value::new("n", &index.to_string())],
        ),
        Doubt::NoTopic(name) => format("'{name}' has no MQTT topic", &[Value::new("name", name)]),
        Doubt::BareTopic { name, topic } => format(
            "'{name}' needs a full MQTT topic (category/field), found '{topic}'",
            &[Value::new("name", name), Value::new("topic", topic)],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_is_told_in_the_language_of_the_window_without_its_cause() {
        crate::i18n::install();
        let _polish = cab_bridge_ui::text::scope("pl");
        let silent = BridgeError::WifiSilent(std::io::Error::other("no data"));
        assert_eq!(text(&silent), "Pulpit nie odpowiada przez Wi-Fi");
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
            text(&BridgeError::Faulty(faults)),
            "Dźwignia „{max}” musi mieć indeks mniejszy niż 8; Lampka 3 musi mieć nazwę"
        );
    }
}
