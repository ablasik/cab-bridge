//! The USB port. Both cores use it: whoever talks to `TinyUSB` holds `GATE`, and core 1 keeps it going a thousand times a second,
//! whatever core 0 draws.

use crate::sdk;
use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;
use dragon_bridge_firmware::hardware::GamepadPort;
use dragon_bridge_firmware::net::{FRAME, Frames};
use dragon_bridge_firmware::state::Gamepad;
use dragon_bridge_firmware::time::{Instant, millis, since};
use dragon_bridge_firmware::usb::{GAMEPAD, Text, configuration, device, gamepad_report, text};
use spin::{Mutex, Once};

static GATE: Mutex<()> = Mutex::new(());
/// Frames of the computer for core 0.
static RECEIVED: Mutex<VecDeque<Vec<u8>>> = Mutex::new(VecDeque::new());
const WAITING: usize = 4;

struct Descriptions {
    device: [u8; 18],
    configuration: Vec<u8>,
    texts: [Vec<u16>; 4],
}

static DESCRIPTIONS: Once<Descriptions> = Once::new();
/// English.
static LANGUAGES: [u16; 2] = [0x0304, 0x0409];

/// The number of this Pico.
fn board() -> [u8; 8] {
    let mut id = sdk::pico_unique_board_id_t::default();
    // SAFETY: the SDK reads it at the start.
    unsafe { sdk::pico_get_unique_board_id(&raw mut id) };
    id.id
}

/// Of the network in the cable: one for the desk and one for the computer, which belong to nobody else.
#[derive(Debug, Clone, Copy)]
pub struct Ends {
    pub desk: [u8; 6],
    pub computer: [u8; 6],
}

pub fn ends() -> Ends {
    let [_, _, _, own @ ..] = board();
    // Locally administered, and not for a group.
    let card = |first: u8| {
        let mut card = [first; 6];
        let [_, rest @ ..] = &mut card;
        *rest = own;
        card
    };
    Ends {
        desk: card(0x02),
        computer: card(0x06),
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::new();
    for byte in bytes {
        // A String takes everything.
        write!(out, "{byte:02X}").unwrap_or_default();
    }
    out
}

/// On core 0, which gets the interrupts.
pub fn start(with_gamepad: bool) {
    DESCRIPTIONS.call_once(|| Descriptions {
        device: device(),
        configuration: configuration(with_gamepad),
        texts: Text::ALL.map(|which| match which {
            Text::Maker | Text::Name => text("DragonBridge"),
            Text::Serial => text(&hex(&board())),
            Text::Card => text(&hex(&ends().computer)),
        }),
    });
    let port = sdk::tusb_rhport_init_t {
        role: sdk::tusb_role_t::TUSB_ROLE_DEVICE,
        speed: sdk::tusb_speed_t::TUSB_SPEED_AUTO,
    };
    let _gate = GATE.lock();
    // SAFETY: once, before anything else of TinyUSB.
    unsafe { sdk::tusb_rhport_init(0, &raw const port) };
}

/// On core 1, as often as possible.
pub fn work() {
    if let Some(_gate) = GATE.try_lock() {
        // SAFETY: under the lock.
        unsafe { sdk::tud_task_ext(0, false) };
    }
}

// ---- The serial port

pub fn is_open() -> bool {
    let _gate = GATE.lock();
    // SAFETY: under the lock.
    unsafe { sdk::tud_cdc_n_connected(0) }
}

pub fn read() -> Option<u8> {
    let _gate = GATE.lock();
    // SAFETY: under the lock.
    let byte = unsafe { sdk::tud_cdc_n_read_char(0) };
    u8::try_from(byte).ok()
}

pub fn room() -> usize {
    let _gate = GATE.lock();
    // SAFETY: under the lock.
    unsafe { sdk::tud_cdc_n_write_available(0) as usize }
}

/// All of it or nothing: half a line is of no use, and waiting would hold up the desk.
pub fn write(data: &[u8]) {
    let _gate = GATE.lock();
    let Ok(length) = u32::try_from(data.len()) else {
        return;
    };
    // SAFETY: under the lock, and the pointer and the length are those of the slice.
    unsafe {
        if sdk::tud_cdc_n_connected(0) && sdk::tud_cdc_n_write_available(0) >= length {
            sdk::tud_cdc_n_write(0, data.as_ptr().cast(), length);
            sdk::tud_cdc_n_write_flush(0);
        }
    }
}

/// A device with its own supply may pull up a data line only while a computer is there.
pub fn join(join: bool) {
    let _gate = GATE.lock();
    // SAFETY: under the lock.
    unsafe {
        if join {
            sdk::tud_connect();
        } else {
            sdk::tud_disconnect();
        }
    }
}

// ---- The gamepad

pub fn gamepad() -> GamepadPort {
    let _gate = GATE.lock();
    // SAFETY: under the lock.
    unsafe {
        if !sdk::tud_mounted() || sdk::tud_suspended() {
            GamepadPort::Away
        } else if sdk::tud_hid_n_ready(0) {
            GamepadPort::Ready
        } else {
            GamepadPort::Busy
        }
    }
}

pub fn send_gamepad(state: &Gamepad) {
    let report = gamepad_report(state);
    let length = u16::try_from(report.len()).unwrap_or(0);
    let _gate = GATE.lock();
    // SAFETY: under the lock. TinyUSB copies the report.
    unsafe { sdk::tud_hid_n_report(0, 0, report.as_ptr().cast(), length) };
}

// ---- The network card

/// When the computer last took a frame.
#[derive(Debug, Clone, Copy)]
pub struct Cable {
    moved: Instant,
}

impl Cable {
    pub const fn new(now: Instant) -> Self {
        Self { moved: now }
    }

    /// Carries the frames between the computer and the network of the cable.
    pub fn carry(&mut self, frames: &mut Frames, now: Instant) {
        let mut got = false;
        while let Some(frame) = received() {
            frames.push(&frame);
            got = true;
        }
        let _gate = GATE.lock();
        if got {
            // SAFETY: under the lock. It hands over what found no room before.
            unsafe { sdk::tud_network_recv_renew() };
        }
        // SAFETY: under the lock.
        let ready = unsafe { sdk::tud_mounted() && !sdk::tud_suspended() };
        while let Some(frame) = frames.front() {
            let length = u16::try_from(frame.len()).unwrap_or(0);
            // SAFETY: under the lock. TinyUSB copies the frame with `tud_network_xmit_cb` before this is over.
            let gone = unsafe {
                let gone = ready && sdk::tud_network_can_xmit(length);
                if gone {
                    sdk::tud_network_xmit(frame.as_ptr().cast_mut().cast(), length);
                }
                gone
            };
            if gone {
                frames.sent();
                self.moved = now;
            } else {
                break;
            }
        }
        // Without a computer, or with one that has no driver for it, they would wait for ever.
        if frames.front().is_none() {
            self.moved = now;
        } else if !ready || since(now, self.moved) > millis(100) {
            frames.forget();
        }
    }
}

fn received() -> Option<Vec<u8>> {
    RECEIVED.lock().pop_front()
}

// ---- What TinyUSB asks. All of it under the lock, from `work` or `carry`.

#[unsafe(no_mangle)]
extern "C" fn tud_descriptor_device_cb() -> *const u8 {
    let all = DESCRIPTIONS.get();
    all.map_or(core::ptr::null(), |all| all.device.as_ptr())
}

#[unsafe(no_mangle)]
extern "C" fn tud_descriptor_configuration_cb(_: u8) -> *const u8 {
    let all = DESCRIPTIONS.get();
    all.map_or(core::ptr::null(), |all| all.configuration.as_ptr())
}

#[unsafe(no_mangle)]
extern "C" fn tud_descriptor_string_cb(number: u8, _: u16) -> *const u16 {
    let Some(place) = usize::from(number).checked_sub(1) else {
        return LANGUAGES.as_ptr();
    };
    let text = DESCRIPTIONS.get().and_then(|all| all.texts.get(place));
    text.map_or(core::ptr::null(), Vec::as_ptr)
}

#[unsafe(no_mangle)]
extern "C" fn tud_hid_descriptor_report_cb(_: u8) -> *const u8 {
    GAMEPAD.as_ptr()
}

/// The desk only sends.
#[unsafe(no_mangle)]
extern "C" fn tud_hid_get_report_cb(
    _: u8,
    _: u8,
    _: sdk::hid_report_type_t::Type,
    _: *mut u8,
    _: u16,
) -> u16 {
    0
}

#[unsafe(no_mangle)]
extern "C" fn tud_hid_set_report_cb(
    _: u8,
    _: u8,
    _: sdk::hid_report_type_t::Type,
    _: *const u8,
    _: u16,
) {
}

#[unsafe(no_mangle)]
extern "C" fn tud_network_init_cb() {
    RECEIVED.lock().clear();
}

/// False: `TinyUSB` keeps it until `tud_network_recv_renew`.
#[unsafe(no_mangle)]
extern "C" fn tud_network_recv_cb(from: *const u8, length: u16) -> bool {
    let length = usize::from(length);
    {
        let mut all = RECEIVED.lock();
        if all.len() >= WAITING {
            return false;
        }
        if length > 0 && length <= FRAME {
            // SAFETY: TinyUSB says where the frame is and how long.
            all.push_back(unsafe { core::slice::from_raw_parts(from, length) }.into());
        }
    }
    // SAFETY: made for this: the next one follows once this function is over.
    unsafe { sdk::tud_network_recv_renew() };
    true
}

#[unsafe(no_mangle)]
extern "C" fn tud_network_xmit_cb(to: *mut u8, frame: *const u8, length: u16) -> u16 {
    // SAFETY: `carry` gave the frame and its length, and asked for so much room.
    unsafe { to.copy_from_nonoverlapping(frame, usize::from(length)) };
    length
}

#[unsafe(no_mangle)]
static mut tud_network_mac_address: [u8; 6] = [0; 6];
