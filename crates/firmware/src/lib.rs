//! What the firmware of the desk decides, without any hardware: the same code runs on the Pico and in the tests.
#![no_std]

extern crate alloc;

pub mod alerts;
#[rustfmt::skip]
pub mod assets;
pub mod buttons;
pub mod charger;
pub mod chips;
pub mod cogging;
pub mod config;
pub mod contacts;
pub mod controls;
pub mod curve;
pub mod desk;
pub mod diagnosis;
pub mod drawing;
pub mod feels;
pub mod field;
pub mod haptic;
pub mod hardware;
pub mod health;
pub mod http;
pub mod knobs;
pub mod lever;
pub mod lever_input;
pub mod module;
pub mod motor;
pub mod motor_text;
pub mod motors;
pub mod net;
pub mod network;
pub mod page;
pub mod picture;
pub mod platform;
pub mod protocol;
pub mod screen;
pub mod settings;
pub mod shared;
pub mod sound;
pub mod state;
pub mod station;
pub mod supply;
pub mod telemetry;
pub mod text;
pub mod texts;
pub mod time;
pub mod tmc;
pub mod units;
pub mod usb;
pub mod web;
pub mod wifi;

/// The lower 16 bits.
pub(crate) const fn low16(value: i32) -> u16 {
    let [a, b, ..] = value.to_le_bytes();
    u16::from_le_bytes([a, b])
}

/// Truncates towards zero; values out of range go to the nearest end.
#[expect(clippy::cast_possible_truncation, reason = "that is what it is for")]
pub(crate) const fn whole(value: f32) -> i32 {
    value as i32
}
