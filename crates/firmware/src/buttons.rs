//! Which contact and which lamp has which bit of the protocol.

use crate::module::{ModuleId, ModuleSet};
use bitflags::bitflags;

bitflags! {
    /// The buttons, and the lamps in them. A button panel counts its contacts from bit 0 on. The desk has the direction
    /// buttons (on a lever module) and the control module, then six bits for each lever module from 12 on, of which the
    /// first three are used, then four more buttons of the control module. A lever pushed into its emergency zone sets the
    /// emergency bit.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct Buttons: u64 {
        const DOORS_LEFT = 1 << 3;
        const DOORS_CLOSE = 1 << 4;
        const DOORS_RIGHT = 1 << 5;
        const ACKNOWLEDGE = 1 << 6;
        const SANDING = 1 << 7;
        const HORN_1 = 1 << 8;
        const EMERGENCY = 1 << 9;
        const HORN_2 = 1 << 10;
        const ETCS = 1 << 11;
        const SPRING_BRAKE = 1 << 60;
        const RELEASE_BRAKE = 1 << 61;
        const CRUISE = 1 << 62;
        const SHUNTING = 1 << 63;
        const _ = !0;
    }

    /// The contacts of a lever module, and the lamps in them.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct ModuleContacts: u8 {
        const FIRST = 1 << 0;
        const SECOND = 1 << 1;
        const THIRD = 1 << 2;
    }
}

/// The contact on each pin of the MCP23017 of the panel, GPA0 to GPA7 and then GPB0 to GPB7. Empty: nothing is there.
pub const PANEL_CONTACTS: [Buttons; 16] = [
    Buttons::HORN_1,
    Buttons::ACKNOWLEDGE,
    Buttons::DOORS_LEFT,
    Buttons::ETCS,
    Buttons::empty(),
    Buttons::SPRING_BRAKE,
    Buttons::RELEASE_BRAKE,
    Buttons::empty(),
    Buttons::CRUISE,
    Buttons::SHUNTING,
    Buttons::empty(),
    Buttons::DOORS_RIGHT,
    Buttons::DOORS_CLOSE,
    Buttons::SANDING,
    Buttons::HORN_2,
    Buttons::empty(),
];

/// The lamp on each output of the two TLC59108F, first the one at 0x44, then the one at 0x45.
const PANEL_LAMPS: [Buttons; 16] = [
    Buttons::RELEASE_BRAKE,
    Buttons::empty(),
    Buttons::DOORS_LEFT,
    Buttons::HORN_1,
    Buttons::ACKNOWLEDGE,
    Buttons::ETCS,
    Buttons::empty(),
    Buttons::SPRING_BRAKE,
    Buttons::SHUNTING,
    Buttons::empty(),
    Buttons::DOORS_RIGHT,
    Buttons::SANDING,
    Buttons::HORN_2,
    Buttons::DOORS_CLOSE,
    Buttons::empty(),
    Buttons::CRUISE,
];

/// The twelve lamps in the order of the lamp test.
const DESK_LAMPS: [Buttons; 12] = [
    Buttons::SPRING_BRAKE,
    Buttons::RELEASE_BRAKE,
    Buttons::CRUISE,
    Buttons::SHUNTING,
    Buttons::DOORS_LEFT,
    Buttons::HORN_1,
    Buttons::ACKNOWLEDGE,
    Buttons::HORN_2,
    Buttons::DOORS_CLOSE,
    Buttons::ETCS,
    Buttons::SANDING,
    Buttons::DOORS_RIGHT,
];

/// An MCP23017 of a button panel has 14 inputs: Microchip lists GPA7 and GPB7 as outputs only. They follow its 16 direct
/// buttons.
pub fn expander_buttons(pressed: u16) -> Buttons {
    let inputs = (pressed & 0x7F) | (pressed >> 1 & 0x3F80);
    Buttons::from_bits_retain(u64::from(inputs) << 16)
}

/// Pressed contacts of the desk panel, port A in the low byte.
pub fn panel_buttons(pressed: u16) -> Buttons {
    let pins = PANEL_CONTACTS.iter().enumerate();
    pins.filter(|(pin, _)| pressed >> pin & 1 == 1)
        .map(|(_, button)| *button)
        .collect()
}

/// Lit buttons to the outputs of the two lamp chips, the one at 0x44 in the low byte.
pub fn panel_lamps(lit: Buttons) -> u16 {
    let outputs = PANEL_LAMPS.iter().enumerate();
    outputs
        .filter(|(_, lamp)| lit.intersects(**lamp))
        .fold(0, |all, (output, _)| all | 1 << output)
}

/// The first bit of a module. The direction buttons have the same bits on every module.
fn first_bit(module: ModuleId, direction: Option<ModuleId>) -> u8 {
    if direction == Some(module) {
        0
    } else {
        12 + module.number() * 6
    }
}

/// Contacts of a lever module as bits of the protocol. `direction` is the module with the direction buttons.
pub fn module_buttons(
    contacts: ModuleContacts,
    module: ModuleId,
    direction: Option<ModuleId>,
) -> Buttons {
    Buttons::from_bits_retain(u64::from(contacts.bits()) << first_bit(module, direction))
}

/// The same way back for the lamps.
pub fn module_lamps(lit: Buttons, module: ModuleId, direction: Option<ModuleId>) -> ModuleContacts {
    let contacts = ModuleContacts::all().iter();
    contacts
        .filter(|contact| lit.contains(module_buttons(*contact, module, direction)))
        .collect()
}

/// Lamps lit at once.
pub const MAX_LAMPS: usize = 24;

/// More are left dark from the highest bit down.
pub fn limit_lamps(lit: Buttons) -> Buttons {
    let mut bits = lit.bits();
    while bits.count_ones() as usize > MAX_LAMPS
        && let Some(last) = bits.checked_ilog2()
    {
        bits &= !(1 << last);
    }
    Buttons::from_bits_retain(bits)
}

/// The first `count` lamps of the desk, for a test without the game: the control module, then every module found.
pub fn test_lamps(count: usize, found: ModuleSet, direction: Option<ModuleId>) -> Buttons {
    let contacts = found.modules().flat_map(|module| {
        let contacts = ModuleContacts::all().iter();
        contacts.map(move |contact| module_buttons(contact, module, direction))
    });
    DESK_LAMPS.into_iter().chain(contacts).take(count).collect()
}
