//! GPIO, PWM and the clock.

use crate::sdk;
use cab_bridge_firmware::hardware::Pin;
use cab_bridge_firmware::time::Instant;

/// The timer of the chip, which both cores share.
pub fn now() -> Instant {
    // SAFETY: only reads the timer.
    Instant::from_ticks(unsafe { sdk::time_us_64() })
}

/// Of the core that asks.
pub fn wait_micros(length: u64) {
    // SAFETY: the timer runs since the start.
    unsafe { sdk::busy_wait_us(length) }
}

const fn number(pin: Pin) -> u32 {
    pin.0 as u32
}

pub fn high(pin: Pin) -> bool {
    // SAFETY: only reads a register.
    unsafe { sdk::gpio_get(number(pin)) }
}

pub fn set(pin: Pin, high: bool) {
    // SAFETY: one write to a register of its own, whichever core does it.
    unsafe { sdk::gpio_put(number(pin), high) }
}

/// An input that a contact connects to ground.
pub fn pulled_up(pin: Pin) {
    // SAFETY: the pin belongs to the caller, as the pin list of the layout says.
    unsafe {
        sdk::gpio_init(number(pin));
        sdk::gpio_pull_up(number(pin));
    }
}

/// An output that starts at this level.
pub fn output(pin: Pin, high: bool) {
    // SAFETY: as above.
    unsafe {
        sdk::gpio_init(number(pin));
        sdk::gpio_put(number(pin), high);
        sdk::gpio_set_dir(number(pin), true);
    }
}

pub fn use_for(pin: Pin, function: sdk::gpio_function_t) {
    // SAFETY: as above.
    unsafe { sdk::gpio_set_function(number(pin), function) }
}

/// A pin that is high for a part of the time.
#[derive(Debug, Clone, Copy)]
pub struct Pulse {
    pin: Pin,
    divider: u8,
}

impl Pulse {
    /// The clock of the chip goes through the divider.
    pub fn new(pin: Pin, divider: u8) -> Self {
        // SAFETY: each pulse of the desk has a slice of its own, see hardware::desk.
        unsafe {
            let slice = sdk::pwm_gpio_to_slice_num(number(pin));
            sdk::pwm_set_clkdiv_int_frac4(slice, divider, 0);
            sdk::pwm_set_gpio_level(number(pin), 0);
            sdk::pwm_set_enabled(slice, true);
        }
        use_for(pin, sdk::gpio_function_rp2350::GPIO_FUNC_PWM);
        Self { pin, divider }
    }

    /// Steps of a period at this frequency in Hz.
    pub fn period(self, hz: u32) -> u32 {
        // SAFETY: only reads the clock tree.
        let clock = unsafe { sdk::clock_get_hz(sdk::clock_num_rp2350::clk_sys) };
        let steps = clock / u32::from(self.divider) / hz.max(1);
        steps.clamp(1, 0xFFFF)
    }

    pub fn set(self, period: u32, on: u32) {
        let wrap = u16::try_from(period.saturating_sub(1)).unwrap_or(u16::MAX);
        let level = u16::try_from(on).unwrap_or(u16::MAX);
        // SAFETY: as above.
        unsafe {
            sdk::pwm_set_wrap(sdk::pwm_gpio_to_slice_num(number(self.pin)), wrap);
            sdk::pwm_set_gpio_level(number(self.pin), level);
        }
    }
}
