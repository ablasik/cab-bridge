//! While core 0 writes the flash, nothing can be read from it, not even the program. Core 1 stays in one function in RAM
//! meanwhile and keeps the motor chips awake.

use crate::sdk;
use crate::wires::{Talk, Talks, Wires};
use cab_bridge_firmware::controls::Vigil;
use core::hint::spin_loop;
use core::sync::atomic::{AtomicBool, Ordering};

/// Core 1 has begun its work.
static RUNS: AtomicBool = AtomicBool::new(false);
static WANTED: AtomicBool = AtomicBool::new(false);
static STANDS: AtomicBool = AtomicBool::new(false);

/// A third of the heartbeat of the chips.
const REPEAT_US: u32 = 8000;
/// The answer of the first module takes less.
const ANSWER_US: u32 = 400;

/// Addresses that the function in RAM needs.
struct Registers {
    clock: *const u32,
    pins_high: *mut u32,
    pins_low: *mut u32,
}

pub fn core1_runs() {
    RUNS.store(true, Ordering::SeqCst);
}

/// On core 0, before the first write into the flash: the other core reads its program from there.
pub fn wait_for_core1() {
    while !RUNS.load(Ordering::SeqCst) {
        spin_loop();
    }
}

pub fn is_wanted() -> bool {
    WANTED.load(Ordering::Relaxed)
}

/// On core 0: `work` may write the flash.
pub fn while_core1_stands(work: impl FnOnce()) {
    let runs = RUNS.load(Ordering::SeqCst);
    WANTED.store(runs, Ordering::SeqCst);
    while runs && !STANDS.load(Ordering::SeqCst) {
        spin_loop();
    }
    // SAFETY: given back below. The handlers of the interrupts are in the flash.
    let before = unsafe { sdk::save_and_disable_interrupts() };
    work();
    // SAFETY: from above.
    unsafe { sdk::restore_interrupts(before) };
    WANTED.store(false, Ordering::SeqCst);
    while STANDS.load(Ordering::SeqCst) {
        spin_loop();
    }
}

/// On core 1, until the flash can be read again.
pub fn keep(wires: Option<&Wires>, vigil: &Vigil) {
    let talks = wires.map_or_else(Talks::new, |wires| wires.talks(vigil));
    // SAFETY: only calculates addresses of registers.
    let registers = unsafe {
        let pins = sdk::board_sio();
        Registers {
            clock: &raw const (*sdk::board_timer()).timerawl,
            pins_high: &raw mut (*pins).gpio_set,
            pins_low: &raw mut (*pins).gpio_clr,
        }
    };
    // SAFETY: as in `while_core1_stands`. The talks and the registers are in RAM and stay until `stand` is back.
    unsafe {
        let before = sdk::save_and_disable_interrupts();
        stand(talks.as_ptr(), talks.len(), &raw const registers);
        sdk::restore_interrupts(before);
    }
}

/// Only plain reads and writes: a call, a table or a check of a slice could be in the flash.
#[unsafe(link_section = ".time_critical.vigil")]
#[inline(never)]
unsafe extern "C" fn stand(talks: *const Talk, count: usize, registers: *const Registers) {
    // SAFETY: the caller gives `count` talks and registers of the chip. A volatile access is one instruction.
    unsafe {
        let Registers {
            clock,
            pins_high,
            pins_low,
        } = *registers;
        STANDS.store(true, Ordering::SeqCst);
        let mut sent = clock.read_volatile().wrapping_sub(REPEAT_US);
        while WANTED.load(Ordering::SeqCst) {
            if clock.read_volatile().wrapping_sub(sent) < REPEAT_US {
                continue;
            }
            sent = clock.read_volatile();
            let mut number = 0;
            while number < count {
                let talk = talks.add(number);
                let uart = (*talk).uart;
                pins_high.write_volatile((*talk).drive);
                let mut byte = 0;
                while byte < size_of::<cab_bridge_firmware::tmc::Frame>() {
                    while (&raw const (*uart).fr).read_volatile() & sdk::BoardUart::UART_FULL != 0 {
                    }
                    let value = (&raw const (*talk).frame)
                        .cast::<u8>()
                        .add(byte)
                        .read_volatile();
                    (&raw mut (*uart).dr).write_volatile(u32::from(value));
                    byte += 1;
                }
                while (&raw const (*uart).fr).read_volatile() & sdk::BoardUart::UART_BUSY != 0 {}
                pins_low.write_volatile((*talk).drive);
                let since = clock.read_volatile();
                while clock.read_volatile().wrapping_sub(since) < ANSWER_US {}
                number += 1;
            }
        }
        STANDS.store(false, Ordering::SeqCst);
    }
}
