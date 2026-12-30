//! What the desk says about itself to a computer: a serial port, a network card and, when the owner wants it, a gamepad.

use crate::net::FRAME;
use crate::state::Gamepad;
use alloc::vec::Vec;

/// Of Raspberry Pi. The app looks for it.
const VENDOR: u16 = 0x2E8A;
/// Of a program for the RP2350 with a serial port.
const PRODUCT: u16 = 0x0009;

/// Places of the texts. 0 is the list of languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Text {
    Maker = 1,
    Name,
    Serial,
    /// The hardware address of the network card, for the computer.
    Card,
}

impl Text {
    pub const ALL: [Self; 4] = [Self::Maker, Self::Name, Self::Serial, Self::Card];
}

/// Interfaces and endpoints. One of 0x80 and more goes to the computer.
mod place {
    pub const SERIAL: u8 = 0;
    pub const NETWORK: u8 = 2;
    pub const GAMEPAD: u8 = 4;
    pub const SERIAL_NOTICE: u8 = 0x81;
    pub const SERIAL_OUT: u8 = 0x02;
    pub const SERIAL_IN: u8 = 0x82;
    pub const NETWORK_NOTICE: u8 = 0x83;
    pub const NETWORK_OUT: u8 = 0x04;
    pub const NETWORK_IN: u8 = 0x84;
    pub const GAMEPAD_IN: u8 = 0x85;
}

/// Longest packet of a data endpoint.
pub const PACKET: u16 = 64;

const INTERFACE: u8 = 4;
const ENDPOINT: u8 = 5;
const ASSOCIATION: u8 = 11;
const HID: u8 = 0x21;
const REPORT: u8 = 0x22;
const CLASS: u8 = 0x24;
const BULK: u8 = 2;
const INTERRUPT: u8 = 3;

const CDC: u8 = 2;
const CDC_DATA: u8 = 10;
const ACM: u8 = 2;
const NCM: u8 = 13;

pub fn device() -> [u8; 18] {
    let [vendor, vendor_high] = VENDOR.to_le_bytes();
    let [product, product_high] = PRODUCT.to_le_bytes();
    let [maker, name, serial] = [Text::Maker, Text::Name, Text::Serial].map(|text| text as u8);
    [
        // USB 2.0, several functions, 64 bytes for questions
        18,
        1,
        0,
        2,
        0xEF,
        2,
        1,
        64, //
        vendor,
        vendor_high,
        product,
        product_high,
        0,
        1, //
        maker,
        name,
        serial,
        1,
    ]
}

const fn bulk(place: u8) -> [u8; 7] {
    let [low, high] = PACKET.to_le_bytes();
    [7, ENDPOINT, place, BULK, low, high, 0]
}

/// USB CDC 1.2, PSTN 1.2 for the serial port.
fn serial_port(out: &mut Vec<u8>) {
    const CONTROL: u8 = place::SERIAL;
    const DATA: u8 = place::SERIAL + 1;
    out.extend([8, ASSOCIATION, CONTROL, 2, CDC, ACM, 0, 0]);
    out.extend([9, INTERFACE, CONTROL, 0, 1, CDC, ACM, 0, 0]);
    out.extend([5, CLASS, 0, 0x20, 1]);
    out.extend([5, CLASS, 1, 0, DATA]);
    out.extend([4, CLASS, 2, 6]);
    out.extend([5, CLASS, 6, CONTROL, DATA]);
    out.extend([7, ENDPOINT, place::SERIAL_NOTICE, INTERRUPT, 8, 0, 16]);
    out.extend([9, INTERFACE, DATA, 0, 2, CDC_DATA, 0, 0, 0]);
    out.extend(bulk(place::SERIAL_OUT));
    out.extend(bulk(place::SERIAL_IN));
}

/// USB CDC 1.2 and NCM 1.0 for the network card.
fn network_card(out: &mut Vec<u8>) {
    const CONTROL: u8 = place::NETWORK;
    const DATA: u8 = place::NETWORK + 1;
    let [frame, frame_high, ..] = FRAME.to_le_bytes();
    let card = Text::Card as u8;
    out.extend([8, ASSOCIATION, CONTROL, 2, CDC, NCM, 0, 0]);
    out.extend([9, INTERFACE, CONTROL, 0, 1, CDC, NCM, 0, 0]);
    out.extend([5, CLASS, 0, 0x10, 1]);
    out.extend([5, CLASS, 6, CONTROL, DATA]);
    out.extend([13, CLASS, 15, card, 0, 0, 0, 0, frame, frame_high, 0, 0, 0]);
    out.extend([6, CLASS, 0x1A, 0, 1, 0]);
    out.extend([7, ENDPOINT, place::NETWORK_NOTICE, INTERRUPT, 64, 0, 50]);
    // Silent until the computer chooses the second form.
    out.extend([9, INTERFACE, DATA, 0, 0, CDC_DATA, 0, 1, 0]);
    out.extend([9, INTERFACE, DATA, 1, 2, CDC_DATA, 0, 1, 0]);
    out.extend(bulk(place::NETWORK_IN));
    out.extend(bulk(place::NETWORK_OUT));
}

/// HID 1.11.
fn gamepad(out: &mut Vec<u8>) {
    const PLACE: u8 = place::GAMEPAD;
    let [length, length_high, ..] = GAMEPAD.len().to_le_bytes();
    let [size, ..] = GamepadBytes::default().len().to_le_bytes();
    out.extend([9, INTERFACE, PLACE, 0, 1, 3, 0, 0, 0]);
    out.extend([9, HID, 0x11, 1, 0, 1, REPORT, length, length_high]);
    // The desk has something new every 8 ms, the computer asks twice as often.
    out.extend([7, ENDPOINT, place::GAMEPAD_IN, INTERRUPT, size, 0, 4]);
}

pub fn configuration(with_gamepad: bool) -> Vec<u8> {
    const HEAD: u8 = 9;
    let mut functions = Vec::new();
    serial_port(&mut functions);
    network_card(&mut functions);
    if with_gamepad {
        gamepad(&mut functions);
    }
    let [length, length_high, ..] = (usize::from(HEAD) + functions.len()).to_le_bytes();
    let interfaces = place::GAMEPAD + u8::from(with_gamepad);
    // From the bus, 500 mA
    let mut all = Vec::from([HEAD, 2, length, length_high, interfaces, 1, 0, 0x80, 250]);
    all.append(&mut functions);
    all
}

/// Six axes of 16 bits, a hat that nobody has and 32 buttons: Windows knows a gamepad with these.
pub static GAMEPAD: [u8; 59] = [
    0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, // a gamepad
    0x09, 0x30, 0x09, 0x31, 0x09, 0x32, 0x09, 0x35, 0x09, 0x33, 0x09,
    0x34, // X, Y, Z, Rz, Rx, Ry
    0x16, 0x01, 0x80, 0x26, 0xFF, 0x7F, // -32767 to 32767
    0x95, 0x06, 0x75, 0x10, 0x81, 0x02, // six of 16 bits
    0x09, 0x39, 0x15, 0x01, 0x25, 0x08, // the hat, 1 to 8
    0x95, 0x01, 0x75, 0x08, 0x81, 0x42, // one of 8 bits, 0 is nothing
    0x05, 0x09, 0x19, 0x01, 0x29, 0x20, // buttons 1 to 32
    0x15, 0x00, 0x25, 0x01, 0x95, 0x20, 0x75, 0x01, 0x81, 0x02, 0xC0,
];

pub type GamepadBytes = [u8; 17];

/// Five levers and the headlight knob, then the first 32 buttons.
pub fn gamepad_report(state: &Gamepad) -> GamepadBytes {
    let mut out = GamepadBytes::default();
    let [a, b, c, d, e, .., knob] = state.axes;
    for (place, axis) in out
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip([a, b, c, d, e, knob])
    {
        // The middle for a lever that has nothing to say.
        let value = axis.map_or(0, |axis| i32::from(axis.get()) * 4 - 32767);
        let value = i16::try_from(value.clamp(-32767, 32767)).unwrap_or(0);
        *place = value.to_le_bytes();
    }
    let [a, b, c, d, ..] = state.buttons.bits().to_le_bytes();
    let [.., w, x, y, z] = &mut out;
    [*w, *x, *y, *z] = [a, b, c, d];
    out
}

/// A text as the computer wants it: its length and UTF-16.
pub fn text(text: &str) -> Vec<u16> {
    let letters: Vec<u16> = text.encode_utf16().take(31).collect();
    let length = u16::try_from(2 * letters.len() + 2).unwrap_or(0);
    core::iter::once(3 << 8 | length).chain(letters).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buttons::Buttons;
    use crate::lever::Position;
    use crate::state::AXES;
    use alloc::vec;

    /// Every part says how long it is, and they fill the whole.
    fn parts(all: &[u8]) -> Vec<&[u8]> {
        let mut rest = all;
        let mut out = vec![];
        while let Some(length) = rest.first() {
            let (part, next) = rest.split_at(usize::from(*length));
            out.push(part);
            rest = next;
        }
        out
    }

    #[test]
    fn the_configuration_adds_up() {
        for with_gamepad in [false, true] {
            let all = configuration(with_gamepad);
            let parts = parts(&all);
            assert_eq!(usize::from(u16::from_le_bytes([all[2], all[3]])), all.len());
            let mut interfaces: Vec<u8> = parts
                .iter()
                .filter(|part| part[1] == INTERFACE)
                .map(|part| part[2])
                .collect();
            interfaces.dedup();
            let count = u8::try_from(interfaces.len()).unwrap();
            assert_eq!((all[4], &interfaces), (count, &(0..count).collect()));
            let mut ends: Vec<u8> = parts
                .iter()
                .filter(|part| part[1] == ENDPOINT)
                .map(|part| part[2])
                .collect();
            let all_ends = ends.len();
            ends.sort_unstable();
            ends.dedup();
            assert_eq!(ends.len(), all_ends);
            assert_eq!(all_ends, if with_gamepad { 7 } else { 6 });
        }
    }

    #[test]
    fn the_network_card_takes_whole_frames() {
        let all = configuration(false);
        let card = parts(&all)
            .into_iter()
            .find(|part| part[1..3] == [CLASS, 15]);
        let card = card.unwrap();
        assert_eq!(usize::from(u16::from_le_bytes([card[8], card[9]])), FRAME);
    }

    #[test]
    fn the_gamepad_reaches_its_ends() {
        let mut state = Gamepad {
            axes: [None; AXES],
            buttons: Buttons::from_bits_retain(0xF_8000_0001),
        };
        state.axes[0] = Some(Position::MAX);
        state.axes[1] = Some(Position::MIN);
        state.axes[AXES - 1] = Some(Position::NEUTRAL);
        let report = gamepad_report(&state);
        let axis = |i: usize| i16::from_le_bytes([report[2 * i], report[2 * i + 1]]);
        assert_eq!([0, 1, 2, 5].map(axis), [32765, -32767, 0, 1]);
        assert_eq!(report[12..], [0, 1, 0, 0, 0x80]);
        // As many bits as the description promises.
        assert_eq!(report.len() * 8, 6 * 16 + 8 + 32);
    }

    #[test]
    fn a_text_says_how_long_it_is() {
        assert_eq!(text("Hi"), [0x0306, 0x48, 0x69]);
    }
}
