//! What the controls need from the Pico. The virtual desk has its own.

use crate::state::Gamepad;
use crate::time::{Duration, Instant};

/// Number of a GPIO.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pin(pub u8);

/// Both layouts.
pub const SDA: Pin = Pin(20);
pub const SCL: Pin = Pin(21);

/// Direct GPIO panel (Eaton M22 buttons).
pub mod panel {
    use super::Pin;

    /// The order is the button number in the protocol.
    pub const BUTTONS: [Pin; 16] = [
        Pin(2),
        Pin(3),
        Pin(4),
        Pin(5),
        Pin(6),
        Pin(7),
        Pin(8),
        Pin(9),
        Pin(10),
        Pin(11),
        Pin(12),
        Pin(13),
        Pin(14),
        Pin(16),
        Pin(18),
        Pin(19),
    ];
    pub const CALIBRATE: Pin = Pin(17);
}

/// Main board of the modular desk, docs/5-electronics.mdx.
pub mod desk {
    use super::Pin;

    pub const MENU_A: Pin = Pin(2);
    pub const MENU_B: Pin = Pin(1);
    pub const MENU_PUSH: Pin = Pin(11);
    pub const LIGHT_A: Pin = Pin(9);
    pub const LIGHT_B: Pin = Pin(8);
    pub const LIGHT_PUSH: Pin = Pin(6);
    /// A PWM slice of its own: GP1, the other pin of the slice, only reads.
    pub const BUZZER: Pin = Pin(0);
    /// The screen on SPI1.
    pub const SCREEN_LIGHT: Pin = Pin(10);
    pub const SCREEN_SELECT: Pin = Pin(19);
    pub const SCREEN_DATA: Pin = Pin(13);
    pub const SCREEN_CLOCK: Pin = Pin(26);
    pub const SCREEN_OUT: Pin = Pin(27);
    /// Data from the microSD card, which shares SPI1 with the screen.
    pub const CARD_OUT: Pin = Pin(12);
    /// RS-485 of the left side on UART0, of the right side on UART1.
    pub const BUS_OUT: [Pin; 2] = [Pin(16), Pin(4)];
    pub const BUS_IN: [Pin; 2] = [Pin(17), Pin(5)];
    pub const BUS_DRIVE: [Pin; 2] = [Pin(18), Pin(3)];
    /// High = the first, the second module of both sides may run.
    pub const RUN: [Pin; 2] = [Pin(14), Pin(15)];
    /// Low = a contact of the button panel changed.
    pub const PANEL_CHANGED: Pin = Pin(22);
    /// High = 12 V on, switched 200 times a second to dim the lamps.
    pub const LAMP_POWER: Pin = Pin(7);
}

/// An input that measures a voltage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Analog {
    Gp26,
    Gp27,
    /// On the desk the voltage at the USB-C socket, through 68k and 10k.
    Gp28,
}

/// The 12 V of all button lamps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LampPower {
    #[default]
    Off,
    /// A fifth of the time.
    Dim,
    Full,
}

/// A chip on the I2C bus did not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Silent;

/// The gamepad at the PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamepadPort {
    Away,
    /// The last report was not fetched yet. Waiting for it would hold up the motors.
    Busy,
    Ready,
}

pub trait Hardware {
    fn now(&self) -> Instant;
    fn wait(&mut self, length: Duration);
    /// Whether a pin is at 3.3 V.
    fn high(&self, pin: Pin) -> bool;
    /// A 12-bit reading across 3.3 V.
    fn sample(&mut self, input: Analog) -> u16;
    /// # Errors
    /// The chip did not answer.
    fn read(&mut self, chip: u8, register: u8, out: &mut [u8]) -> Result<(), Silent>;
    /// # Errors
    /// The chip did not answer.
    fn write(&mut self, chip: u8, register: u8, data: &[u8]) -> Result<(), Silent>;
    /// Whether a chip has this address.
    fn probe(&mut self, chip: u8) -> bool;
    fn lamp_power(&mut self, power: LampPower);
    /// Sends to the PC over the cable. A frame that does not fit is left out: a PC that stopped reading must not stall
    /// the controls.
    fn send_frame(&mut self, frame: &str);
    fn gamepad(&self) -> GamepadPort;
    fn send_gamepad(&mut self, report: &Gamepad);
}
