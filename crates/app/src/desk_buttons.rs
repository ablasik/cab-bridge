//! The buttons of the desk by their number in the protocol (docs/7-software.mdx).

use crate::i18n::Value;
use crate::i18n::{self, tr};

/// Bit the desk sets while a lever is pushed into its emergency zone.
pub const EMERGENCY_BUTTON: u8 = 9;

/// A button on the panel.
pub struct DeskButton {
    pub index: u8,
    pub name: &'static str,
}

const fn button(index: u8, name: &'static str) -> DeskButton {
    DeskButton { index, name }
}

pub const DESK_BUTTONS: [DeskButton; 18] = [
    button(2, /* tr */ "Direction back"),
    button(1, /* tr */ "Direction neutral"),
    button(0, /* tr */ "Direction forward"),
    button(38, /* tr */ "Cab on or off"),
    button(37, /* tr */ "Pantographs up or down"),
    button(36, /* tr */ "Main switch"),
    button(60, /* tr */ "Spring brake"),
    button(61, /* tr */ "Release the brake"),
    button(62, /* tr */ "Cruise control"),
    button(63, /* tr */ "Shunting mode"),
    button(11, /* tr */ "ETCS"),
    button(3, /* tr */ "Doors left"),
    button(4, /* tr */ "Close doors"),
    button(5, /* tr */ "Doors right"),
    button(6, /* tr */ "SHP and CA"),
    button(8, /* tr */ "Horn 1"),
    button(10, /* tr */ "Horn 2"),
    button(7, /* tr */ "Sand"),
];

/// What the window calls a button.
pub fn name_of(index: u8, desk: bool) -> String {
    if desk && index == EMERGENCY_BUTTON {
        return tr("End of a lever").to_owned();
    }
    match DESK_BUTTONS.iter().find(|b| desk && b.index == index) {
        Some(known) => tr(known.name).to_owned(),
        None => i18n::format("Button {n}", &[Value::new("n", &index.to_string())]),
    }
}
