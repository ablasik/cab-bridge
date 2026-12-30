//! A desk in software for the tests of the firmware: the chips as far as the firmware uses them, their buses with their
//! delays, and a lever on each motor. The motor chips calculate in the units the firmware assumes, so this proves the law
//! and the order of things, not the units.
#![expect(
    clippy::cast_possible_truncation,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "a test ends at the first thing that no desk does"
)]

pub mod alive;
pub mod bench;
pub mod board;
pub mod chip;
pub mod game;
pub mod lever;
pub mod ribbons;
pub mod whole;
