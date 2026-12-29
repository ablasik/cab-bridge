//! The buttons of the desk by their number in the protocol (docs/7-software.mdx).

use crate::i18n::Value;
use crate::i18n::{self, tr};

/// Bit the desk sets while a lever is pushed into its emergency zone.
pub const EMERGENCY_BUTTON: u8 = 9;

/// A button on the panel picture.
pub struct DeskButton {
    pub index: u8,
    pub name: &'static str,
    /// Place in percent of the picture.
    pub x: f32,
    pub y: f32,
}

const fn button(index: u8, name: &'static str, x: f32, y: f32) -> DeskButton {
    DeskButton { index, name, x, y }
}

pub const DESK_BUTTONS: [DeskButton; 18] = [
    button(2, /* tr */ "Direction back", 8.2, 18.11),
    button(1, /* tr */ "Direction neutral", 15.57, 18.11),
    button(0, /* tr */ "Direction forward", 22.95, 18.11),
    button(38, /* tr */ "Cab on or off", 76.83, 18.11),
    button(37, /* tr */ "Pantographs up or down", 84.21, 18.11),
    button(36, /* tr */ "Main switch", 91.58, 18.11),
    button(60, /* tr */ "Spring brake", 35.14, 48.62),
    button(61, /* tr */ "Release the brake", 44.97, 48.62),
    button(62, /* tr */ "Cruise control", 54.81, 48.62),
    button(63, /* tr */ "Shunting mode", 64.64, 48.62),
    button(11, /* tr */ "ETCS", 35.14, 63.8),
    button(3, /* tr */ "Doors left", 44.97, 63.8),
    button(4, /* tr */ "Close doors", 54.81, 63.8),
    button(5, /* tr */ "Doors right", 64.64, 63.8),
    button(6, /* tr */ "SHP and CA", 35.14, 78.99),
    button(8, /* tr */ "Horn 1", 44.97, 78.99),
    button(10, /* tr */ "Horn 2", 54.81, 78.99),
    button(7, /* tr */ "Sand", 64.64, 78.99),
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
