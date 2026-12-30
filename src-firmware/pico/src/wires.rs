//! The RS-485 of both sides, and the reset lines of the modules.

use crate::pins::{self, output, pulled_up};
use crate::sdk;
use dragon_bridge_firmware::controls::Vigil;
use dragon_bridge_firmware::hardware::{Pin, desk};
use dragon_bridge_firmware::module::{Place, Side};
use dragon_bridge_firmware::motors::MotorWires;
use dragon_bridge_firmware::tmc::Frame;

/// The bootloader finds out the first one by itself, up to 250000 (tmc9660.pdf p. 73).
const SLOW_HZ: u32 = 115_200;
const FAST_HZ: u32 = 1_000_000;

struct Wire {
    uart: *mut sdk::uart_inst_t,
    drive: Pin,
    is_fast: bool,
}

pub struct Wires([Wire; 2]);

// SAFETY: made before core 1 starts, and only used there afterwards.
unsafe impl Send for Wires {}

impl Wires {
    /// All modules stay in reset.
    pub fn new() -> Self {
        for line in desk::RUN {
            output(line, false);
        }
        // SAFETY: there are two of them.
        let [left, right] = [0, 1].map(|number| unsafe { sdk::uart_get_instance(number) });
        let [left_out, right_out] = desk::BUS_OUT;
        let [left_in, right_in] = desk::BUS_IN;
        let [left_drive, right_drive] = desk::BUS_DRIVE;
        Self([
            Wire::new(left, left_out, left_in, left_drive),
            Wire::new(right, right_out, right_in, right_drive),
        ])
    }

    const fn wire(&mut self, side: Side) -> &mut Wire {
        let Self([left, right]) = self;
        match side {
            Side::Left => left,
            Side::Right => right,
        }
    }
}

impl Wire {
    fn new(uart: *mut sdk::uart_inst_t, out: Pin, back: Pin, drive: Pin) -> Self {
        output(drive, false);
        // SAFETY: a UART of the chip, which nothing else uses.
        unsafe { sdk::uart_init(uart, SLOW_HZ) };
        // Nobody drives this line while the desk sends.
        pulled_up(back);
        pins::use_for(out, sdk::gpio_function_rp2350::GPIO_FUNC_UART);
        pins::use_for(back, sdk::gpio_function_rp2350::GPIO_FUNC_UART);
        Self {
            uart,
            drive,
            is_fast: false,
        }
    }

    fn next(&self) -> Option<u8> {
        // SAFETY: the UART was started in `new`.
        unsafe { sdk::uart_is_readable(self.uart).then(|| sdk::uart_getc(self.uart)) }
    }
}

impl MotorWires for Wires {
    /// Waits until the frame is out, 90 us with 1 Mbit/s: the chip answers soon after it, and the bus has to be free by
    /// then.
    fn send(&mut self, side: Side, data: &[u8], fast: bool) {
        let wire = self.wire(side);
        if fast != wire.is_fast {
            wire.is_fast = fast;
            // SAFETY: as above.
            unsafe { sdk::uart_set_baudrate(wire.uart, if fast { FAST_HZ } else { SLOW_HZ }) };
        }
        while wire.next().is_some() {}
        pins::set(wire.drive, true);
        // SAFETY: the pointer and the length are those of the slice.
        unsafe {
            sdk::uart_write_blocking(wire.uart, data.as_ptr(), data.len());
            sdk::uart_tx_wait_blocking(wire.uart);
        }
        pins::set(wire.drive, false);
    }

    fn receive(&mut self, side: Side, data: &mut [u8]) -> usize {
        let wire = self.wire(side);
        let mut got = 0;
        for (place, byte) in data.iter_mut().zip(core::iter::from_fn(|| wire.next())) {
            *place = byte;
            got += 1;
        }
        got
    }

    fn run(&mut self, line: Place, on: bool) {
        let [first, second] = desk::RUN;
        let pin = match line {
            Place::First => first,
            Place::Second => second,
        };
        pins::set(pin, on);
    }
}

/// One frame with all it needs, so that nothing has to be looked up in the flash.
#[derive(Debug, Clone, Copy)]
pub struct Talk {
    pub uart: *mut sdk::uart_hw_t,
    /// The bit of the pin that drives the bus.
    pub drive: u32,
    pub frame: Frame,
}

pub type Talks = heapless::Vec<Talk, 4>;

impl Wires {
    /// The first modules of both sides, then the second ones.
    pub fn talks(&self, vigil: &Vigil) -> Talks {
        let mut talks = Talks::new();
        for place in 0..2 {
            for (wire, frames) in self.0.iter().zip(vigil) {
                if let Some(frame) = frames.get(place) {
                    let talk = Talk {
                        // SAFETY: only calculates the address of the registers.
                        uart: unsafe { sdk::uart_get_hw(wire.uart) },
                        drive: 1 << wire.drive.0,
                        frame: *frame,
                    };
                    // There is room for four.
                    talks.push(talk).unwrap_or_default();
                }
            }
        }
        talks
    }
}
