//! The firmware on the hardware of the Pico 2 and the Pico 2 W. Everything the desk does is in `cab-bridge-firmware`, here
//! are only the pins, the USB port and the radio.
//!
//! Core 1 has the levers, the buttons and the USB port, a thousand times a second. Core 0 has everything that may take longer:
//! the screen, the networks, the settings.
#![no_std]

extern crate alloc;

mod board;
mod flash;
mod memory;
mod panel;
mod pico;
mod pins;
#[cfg(not(feature = "radio"))]
#[path = "no_radio.rs"]
mod radio;
#[cfg(feature = "radio")]
mod radio;
mod sdk;
mod usb;
mod vigil;
mod wires;

use alloc::boxed::Box;
use board::Board;
use cab_bridge_firmware::chips::find_desk;
use cab_bridge_firmware::config::{Config, Layout};
use cab_bridge_firmware::controls::Controls;
use cab_bridge_firmware::desk::{Desk, Start};
use cab_bridge_firmware::module::{Place, Side};
use cab_bridge_firmware::motors::MotorWires;
use cab_bridge_firmware::net::Question;
use cab_bridge_firmware::station::Station;
use core::cell::UnsafeCell;
use pico::{Memo, Pico};
use spin::Mutex;
use wires::Wires;

/// Longer than a slow web request.
const WATCHDOG_MS: u32 = 15_000;

/// The longest page while it is made.
const PAGE_ROOM: usize = 60 * 1024;

/// The SDK gives core 0 2 KB, which is too little for a page of the configurator. Core 1 gets what the SDK has for both.
#[repr(C, align(32))]
struct Stack(UnsafeCell<[u8; STACK]>);

// SAFETY: only core 0 uses it, as its stack.
unsafe impl Sync for Stack {}

const STACK: usize = 32 * 1024;
static CORE0: Stack = Stack(UnsafeCell::new([0; STACK]));

/// The SDK calls it on core 0 once the clocks and the memory are ready. From here on the larger stack is in use, and running over
/// its end is a fault instead of broken data.
#[unsafe(naked)]
#[unsafe(no_mangle)]
extern "C" fn main() -> ! {
    core::arch::naked_asm!(
        "ldr r0, ={stack}",
        "ldr r1, ={size}",
        "add r1, r0",
        "movs r2, #0",
        "msr msplim, r2",
        "mov sp, r1",
        "msr msplim, r0",
        "b {run}",
        stack = sym CORE0,
        size = const STACK,
        run = sym core0,
    )
}

/// The button panel has no motors.
struct MaybeWires(Option<Wires>);

impl MotorWires for MaybeWires {
    fn send(&mut self, side: Side, data: &[u8], fast: bool) {
        if let Some(wires) = &mut self.0 {
            wires.send(side, data, fast);
        }
    }

    fn receive(&mut self, side: Side, data: &mut [u8]) -> usize {
        let wires = self.0.as_mut();
        wires.map_or(0, |wires| wires.receive(side, data))
    }

    fn run(&mut self, line: Place, on: bool) {
        if let Some(wires) = &mut self.0 {
            wires.run(line, on);
        }
    }
}

type Core1 = Controls<Board, MaybeWires>;

/// On its way from core 0 to core 1.
static CONTROLS: Mutex<Option<Box<Core1>>> = Mutex::new(None);

#[inline(never)]
fn hand_over(board: Board, wires: MaybeWires, config: &Config, on_main_board: bool) {
    let controls = Controls::new(board, wires, config, on_main_board);
    *CONTROLS.lock() = Some(Box::new(controls));
}

/// In a function of its own, so that the stack is free again afterwards.
#[inline(never)]
fn start() -> Box<Station<Pico>> {
    let mut board = Board::new();
    let on_main_board = find_desk(&mut board);
    let mut desk = Desk::new(Pico::new(), on_main_board);
    let layout = desk.config.layout;
    Memo::renew(&desk.config);
    board.set_up(layout);
    let wires = MaybeWires((layout == Layout::Platform).then(Wires::new));
    desk.platform.set_up(layout);
    usb::start(desk.config.gamepad);
    hand_over(board, wires, &desk.config, on_main_board);
    // SAFETY: core 0 left this memory in `main`, so it belongs to core 1 from now on.
    unsafe {
        let size = sdk::board_stack_size() as usize;
        sdk::multicore_launch_core1_with_stack(Some(core1), sdk::board_stack(), size);
    }
    vigil::wait_for_core1();
    Box::new(Station::new(desk))
}

extern "C" fn core0() -> ! {
    let mut station = start();
    // SAFETY: nothing else uses the watchdog.
    unsafe { sdk::watchdog_enable(WATCHDOG_MS, true) };
    loop {
        match station.poll() {
            None => {}
            Some(Start::Firmware) => restart(),
            // SAFETY: the desk starts as a USB drive. It never comes back here.
            Some(Start::UsbDrive) => unsafe { sdk::rom_reset_usb_boot(0, 0) },
        }
        station.desk().platform.work();
        if let Some(Question { request, ends }) = station
            .desk()
            .platform
            .net()
            .question(memory::memory().free > PAGE_ROOM)
        {
            let answer = station.answer(&request, ends);
            station.desk().platform.net().answer(&answer);
        }
        if station.is_alive() {
            // SAFETY: as above.
            unsafe { sdk::watchdog_update() };
        }
    }
}

extern "C" fn core1() {
    // SAFETY: the end of the stack of this core. Running over it is a fault instead of broken data.
    unsafe {
        let end = sdk::board_stack();
        core::arch::asm!("msr msplim, {}", in(reg) end);
    }
    let Some(mut controls) = CONTROLS.lock().take() else {
        return;
    };
    vigil::core1_runs();
    loop {
        if vigil::is_wanted() {
            let frames = controls.stand_still();
            vigil::keep(controls.wires().0.as_ref(), &frames);
            controls.go_on();
        }
        controls.poll(&Memo);
        usb::work();
    }
}

/// The chips of the motors let go: their reset lines are low until the desk works again.
fn restart() -> ! {
    // SAFETY: only starts the timer of the watchdog.
    unsafe { sdk::watchdog_reboot(0, 0, 1) };
    loop {
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    restart()
}
