//! Lines between the desk and `CabBridge`, see docs/7-software.mdx.

use crate::buttons::Buttons;
use crate::lever::Position;
use core::fmt::Write as _;
use crc::{CRC_16_IBM_3740, Crc};

pub const FRAME_SIZE: usize = 96;
pub type Line = heapless::String<FRAME_SIZE>;

/// The checksum used for every line.
pub const CRC: Crc<u16> = Crc::<u16>::new(&CRC_16_IBM_3740);

/// A line with its checksum and its end. Nothing when it does not fit.
pub fn line(content: core::fmt::Arguments<'_>) -> Option<Line> {
    let mut line = Line::new();
    line.write_fmt(content).ok()?;
    let sum = CRC.checksum(line.as_bytes());
    writeln!(line, "|C,{sum:04X}").ok()?;
    Some(line)
}

/// The axes and the buttons, 125 times a second.
pub fn frame(axes: &[Option<Position>], buttons: Buttons) -> Option<Line> {
    struct Axes<'a>(&'a [Option<Position>]);
    impl core::fmt::Display for Axes<'_> {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            // -1: not there or not calibrated.
            let mut axes = self.0.iter();
            axes.try_for_each(|axis| write!(f, ",{}", axis.map_or(-1, |at| i32::from(at.get()))))
        }
    }
    line(format_args!("$A{}|B,{:016X}", Axes(axes), buttons.bits()))
}

/// Position of the headlight knob as a lever value, so a profile can name every setting.
pub fn knob_position(setting: u8, settings: u8) -> Position {
    let last = i32::from(settings).max(2) - 1;
    Position::nearest(i32::from(setting) * i32::from(Position::MAX.get()) / last)
}
