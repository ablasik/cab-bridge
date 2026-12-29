//! The buttons of the desk by their number in the protocol (docs/7-software.mdx).

use crate::i18n::{self, tr};

/// Bit the desk sets while a lever is pushed into its emergency zone.
pub const EMERGENCY_BUTTON: u8 = 9;

/// Number, name, and place in percent of the panel picture.
pub const DESK_BUTTONS: [(u8, &str, f32, f32); 18] = [
    (2, /* tr */ "Direction back", 8.2, 18.11),
    (1, /* tr */ "Direction neutral", 15.57, 18.11),
    (0, /* tr */ "Direction forward", 22.95, 18.11),
    (38, /* tr */ "Cab on or off", 76.83, 18.11),
    (37, /* tr */ "Pantographs up or down", 84.21, 18.11),
    (36, /* tr */ "Main switch", 91.58, 18.11),
    (60, /* tr */ "Spring brake", 35.14, 48.62),
    (61, /* tr */ "Release the brake", 44.97, 48.62),
    (62, /* tr */ "Cruise control", 54.81, 48.62),
    (63, /* tr */ "Shunting mode", 64.64, 48.62),
    (11, /* tr */ "ETCS", 35.14, 63.8),
    (3, /* tr */ "Doors left", 44.97, 63.8),
    (4, /* tr */ "Close doors", 54.81, 63.8),
    (5, /* tr */ "Doors right", 64.64, 63.8),
    (6, /* tr */ "SHP and CA", 35.14, 78.99),
    (8, /* tr */ "Horn 1", 44.97, 78.99),
    (10, /* tr */ "Horn 2", 54.81, 78.99),
    (7, /* tr */ "Sand", 64.64, 78.99),
];

/// What the window calls a button.
pub fn name_of(index: u8, desk: bool) -> String {
    if desk && index == EMERGENCY_BUTTON {
        return tr("End of a lever").to_owned();
    }
    match DESK_BUTTONS.iter().find(|b| desk && b.0 == index) {
        Some(known) => tr(known.1).to_owned(),
        None => i18n::format("Button {n}", &[("n", &index.to_string())]),
    }
}
