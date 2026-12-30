//! What core 1 uses: contacts, voltages, the I2C bus and the lamps.

use crate::pins::{self, Pulse, now, wait_micros};
use crate::{sdk, usb};
use dragon_bridge_firmware::config::Layout;
use dragon_bridge_firmware::hardware::{
    Analog, GamepadPort, Hardware, LampPower, Pin, SCL, SDA, Silent, desk, panel,
};
use dragon_bridge_firmware::state::Gamepad;
use dragon_bridge_firmware::time::{Duration, Instant};

const BUS_HZ: u32 = 400_000;
/// A chip answers in a fraction of it.
const PATIENCE_US: u32 = 5000;

/// 200 pulses a second. Fewer flicker, more make the lamps whistle.
const LAMP_HZ: u32 = 200;
const LAMP_DIVIDER: u8 = 75;

pub struct Board {
    bus: *mut sdk::i2c_inst_t,
    /// Only the desk has it.
    lamps: Option<Pulse>,
}

// SAFETY: core 0 makes it and gives it to core 1.
unsafe impl Send for Board {}

impl Board {
    /// Only the bus, which both layouts have: what is on it decides which one this is.
    pub fn new() -> Self {
        // SAFETY: the first of the two I2C blocks, which nothing else uses.
        let bus = unsafe { sdk::board_i2c() };
        let mut board = Self { bus, lamps: None };
        board.start_bus();
        board
    }

    fn start_bus(&mut self) {
        // SAFETY: as in `new`.
        unsafe { sdk::i2c_init(self.bus, BUS_HZ) };
        for pin in [SDA, SCL] {
            pins::pulled_up(pin);
            pins::use_for(pin, sdk::gpio_function_rp2350::GPIO_FUNC_I2C);
            // The cable to the panel has a capacitance of its own.
            // SAFETY: only this pin.
            unsafe {
                let strong = sdk::gpio_drive_strength::GPIO_DRIVE_STRENGTH_12MA;
                sdk::gpio_set_drive_strength(u32::from(pin.0), strong);
            }
        }
    }

    pub fn set_up(&mut self, layout: Layout) {
        // SAFETY: once, before the first sample.
        unsafe { sdk::adc_init() };
        match layout {
            Layout::Panel => {
                for pin in panel::BUTTONS.into_iter().chain([panel::CALIBRATE]) {
                    pins::pulled_up(pin);
                }
                for pin in [26, 27, 28] {
                    // SAFETY: the potentiometers of the panel.
                    unsafe { sdk::adc_gpio_init(pin) };
                }
            }
            Layout::Platform => {
                let knobs = [
                    desk::MENU_A,
                    desk::MENU_B,
                    desk::MENU_PUSH,
                    desk::LIGHT_A,
                    desk::LIGHT_B,
                    desk::LIGHT_PUSH,
                    desk::PANEL_CHANGED,
                ];
                knobs.into_iter().for_each(pins::pulled_up);
                // SAFETY: the divider of the supply voltage.
                unsafe { sdk::adc_gpio_init(28) };
                self.lamps = Some(Pulse::new(desk::LAMP_POWER, LAMP_DIVIDER));
            }
        }
    }

    /// A chip that was interrupted in an answer holds the data line until it has sent the rest: nine clocks at most.
    fn free_bus(&mut self) {
        // SAFETY: as in `new`.
        unsafe { sdk::i2c_deinit(self.bus) };
        pins::pulled_up(SDA);
        pins::pulled_up(SCL);
        // Low is driven, high only pulled: a chip may hold the clock.
        let drive = |pin: Pin, low: bool| {
            pins::set(pin, false);
            // SAFETY: only this pin.
            unsafe { sdk::gpio_set_dir(u32::from(pin.0), low) };
            wait_micros(5);
        };
        for _ in 0..9 {
            if pins::high(SDA) {
                break;
            }
            drive(SCL, true);
            drive(SCL, false);
        }
        // A stop: the data line goes up while the clock is high.
        drive(SDA, true);
        drive(SDA, false);
        self.start_bus();
    }

    /// Whether a transfer moved all its bytes.
    fn check(&mut self, moved: i32, length: usize) -> Result<(), Silent> {
        if usize::try_from(moved) == Ok(length) {
            return Ok(());
        }
        if moved == sdk::pico_error_codes::PICO_ERROR_TIMEOUT {
            self.free_bus();
        }
        Err(Silent)
    }

    fn send(&mut self, chip: u8, data: &[u8], hold: bool) -> Result<(), Silent> {
        // SAFETY: the pointer and the length are those of the slice.
        let moved = unsafe {
            sdk::i2c_write_timeout_us(self.bus, chip, data.as_ptr(), data.len(), hold, PATIENCE_US)
        };
        self.check(moved, data.len())
    }

    fn receive(&mut self, chip: u8, out: &mut [u8]) -> Result<(), Silent> {
        // SAFETY: as in `send`.
        let moved = unsafe {
            sdk::i2c_read_timeout_us(
                self.bus,
                chip,
                out.as_mut_ptr(),
                out.len(),
                false,
                PATIENCE_US,
            )
        };
        self.check(moved, out.len())
    }
}

impl Hardware for Board {
    fn now(&self) -> Instant {
        now()
    }

    fn wait(&mut self, length: Duration) {
        wait_micros(length.as_ticks());
    }

    fn high(&self, pin: Pin) -> bool {
        pins::high(pin)
    }

    fn sample(&mut self, input: Analog) -> u16 {
        // SAFETY: only core 1 samples, after `set_up`.
        unsafe {
            sdk::adc_select_input(match input {
                Analog::Gp26 => 0,
                Analog::Gp27 => 1,
                Analog::Gp28 => 2,
            });
            sdk::adc_read()
        }
    }

    fn read(&mut self, chip: u8, register: u8, out: &mut [u8]) -> Result<(), Silent> {
        self.send(chip, &[register], true)?;
        self.receive(chip, out)
    }

    fn write(&mut self, chip: u8, register: u8, data: &[u8]) -> Result<(), Silent> {
        /// The longest one sets a lamp chip up.
        const LONGEST: usize = 32;
        let mut all = heapless::Vec::<u8, LONGEST>::new();
        all.push(register).map_err(|_| Silent)?;
        all.extend_from_slice(data).map_err(|_| Silent)?;
        self.send(chip, &all, false)
    }

    fn probe(&mut self, chip: u8) -> bool {
        self.receive(chip, &mut [0]).is_ok()
    }

    fn lamp_power(&mut self, power: LampPower) {
        if let Some(lamps) = self.lamps {
            let period = lamps.period(LAMP_HZ);
            lamps.set(
                period,
                match power {
                    LampPower::Off => 0,
                    LampPower::Dim => period / 5,
                    LampPower::Full => period,
                },
            );
        }
    }

    fn send_frame(&mut self, frame: &str) {
        usb::write(frame.as_bytes());
    }

    fn gamepad(&self) -> GamepadPort {
        usb::gamepad()
    }

    fn send_gamepad(&mut self, report: &Gamepad) {
        usb::send_gamepad(report);
    }
}
