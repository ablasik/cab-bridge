//! The radio of the Pico 2 W. Its driver works only when core 0 calls it, so nothing here can come in between.

use crate::sdk;
use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;
use cab_bridge_firmware::net::{Frames, GROUP, Link};
use cab_bridge_firmware::platform::RadioLink;
use cab_bridge_firmware::wifi::{WifiNetwork, WifiProblem, tidy};
use core::ffi::{c_int, c_void};
use core::sync::atomic::{AtomicBool, Ordering};
use spin::Mutex;

/// A frame from the air.
struct Received {
    link: Link,
    frame: Vec<u8>,
}

static RECEIVED: Mutex<VecDeque<Received>> = Mutex::new(VecDeque::new());
const WAITING: usize = 4;
/// The desk is in the home network.
static UP: AtomicBool = AtomicBool::new(false);
static FOUND: Mutex<Vec<WifiNetwork>> = Mutex::new(Vec::new());
/// Networks kept from a search. The strongest ones come out of it.
const MOST: usize = 40;

const HOME: c_int = sdk::BoardRadio::RADIO_HOME.cast_signed();
const SETUP: c_int = sdk::BoardRadio::RADIO_SETUP.cast_signed();
/// Pins of the radio chip.
const LAMP: u32 = 0;
const FIVE_VOLTS: u32 = 2;

fn driver() -> *mut sdk::cyw43_t {
    &raw mut sdk::cyw43_state
}

pub struct Radio {
    /// Its program was loaded.
    works: bool,
    searches: bool,
}

/// The state of the home network, without the address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    Yes,
    No(RadioLink),
}

impl Radio {
    pub fn new() -> Self {
        // SAFETY: once, on core 0.
        let works = unsafe { sdk::cyw43_arch_init() } == 0;
        if works {
            // SAFETY: the driver works.
            unsafe {
                sdk::cyw43_arch_enable_sta_mode();
                // The desk has a supply of its own, and a late lever is worse than some milliwatts.
                sdk::cyw43_wifi_pm(driver(), sdk::board_radio_awake());
            }
        }
        Self {
            works,
            searches: false,
        }
    }

    /// The hardware addresses in the home network and in the one of the desk.
    pub fn cards(&self) -> [[u8; 6]; 2] {
        [HOME, SETUP].map(|network| {
            let mut card = [0; 6];
            if self.works {
                // SAFETY: the driver writes six bytes.
                unsafe { sdk::cyw43_wifi_get_mac(driver(), network, card.as_mut_ptr()) };
            }
            card
        })
    }

    pub fn work(&self) {
        if self.works {
            // SAFETY: the driver works, and this is core 0.
            unsafe { sdk::cyw43_arch_poll() };
        }
    }

    pub fn lamp(&self, on: bool) {
        if self.works {
            // SAFETY: as above.
            unsafe { sdk::cyw43_arch_gpio_put(LAMP, on) };
        }
    }

    pub fn five_volts(&self) -> bool {
        // SAFETY: as above.
        self.works && unsafe { sdk::cyw43_arch_gpio_get(FIVE_VOLTS) }
    }

    pub fn join(&self, name: &[u8], password: &str) {
        if !self.works {
            return;
        }
        self.leave();
        let how = if password.is_empty() {
            sdk::CYW43_AUTH_OPEN
        } else {
            sdk::CYW43_AUTH_WPA3_WPA2_AES_PSK
        };
        // SAFETY: the pointers and the lengths are those of the slices. A failure shows as a link that does not come up.
        unsafe {
            sdk::cyw43_wifi_join(
                driver(),
                name.len(),
                name.as_ptr(),
                password.len(),
                password.as_ptr(),
                how,
                core::ptr::null(),
                sdk::CYW43_CHANNEL_NONE,
            );
        }
    }

    pub fn leave(&self) {
        UP.store(false, Ordering::Relaxed);
        if self.works {
            // SAFETY: as above.
            unsafe { sdk::cyw43_wifi_leave(driver(), HOME) };
        }
    }

    pub fn joined(&self) -> Joined {
        if !self.works {
            return Joined::No(RadioLink::Down);
        }
        if UP.load(Ordering::Relaxed) {
            return Joined::Yes;
        }
        // SAFETY: only reads the state of the driver.
        let status = unsafe { sdk::cyw43_wifi_link_status(driver(), HOME) };
        // The numbers of cyw43.h, where the errors are in brackets, which bindgen does not read. The status says 1 all the
        // time while the desk joins.
        match status {
            -1 => Joined::No(RadioLink::Failed(WifiProblem::NoAnswer)),
            -2 => Joined::No(RadioLink::Failed(WifiProblem::NotFound)),
            -3 => Joined::No(RadioLink::Failed(WifiProblem::WrongPassword)),
            _ => Joined::No(RadioLink::Down),
        }
    }

    /// Lets through what is for everybody who answers to names.
    pub fn hear_names() {
        let [_, b, c, d] = GROUP.octets();
        let mut group = [1, 0, 0x5E, b & 0x7F, c, d];
        // SAFETY: the driver reads six bytes.
        unsafe { sdk::cyw43_wifi_update_multicast_filter(driver(), group.as_mut_ptr(), true) };
    }

    pub fn strength(&self) -> i32 {
        let mut strength = 0;
        if self.works {
            // SAFETY: the driver writes one number.
            unsafe { sdk::cyw43_wifi_get_rssi(driver(), &raw mut strength) };
        }
        strength
    }

    pub fn search(&mut self) {
        if !self.works {
            return;
        }
        FOUND.lock().clear();
        let mut everything = sdk::cyw43_wifi_scan_options_t::default();
        // SAFETY: the driver copies the options, and `found` needs no environment.
        let started = unsafe {
            sdk::cyw43_wifi_scan(
                driver(),
                &raw mut everything,
                core::ptr::null_mut(),
                Some(found),
            )
        };
        self.searches = started == 0;
    }

    pub fn found(&self) -> Option<Vec<WifiNetwork>> {
        // SAFETY: only reads the state of the driver.
        if self.searches && unsafe { sdk::cyw43_wifi_scan_active(driver()) } {
            return None;
        }
        Some(tidy(FOUND.lock().clone()))
    }

    pub fn open_setup(&self, name: &str, password: &str) -> bool {
        if !self.works {
            return false;
        }
        // SAFETY: the pointers and the lengths are those of the texts, which the driver copies.
        unsafe {
            let radio = driver();
            sdk::cyw43_wifi_ap_set_ssid(radio, name.len(), name.as_ptr());
            sdk::cyw43_wifi_ap_set_password(radio, password.len(), password.as_ptr());
            sdk::cyw43_wifi_ap_set_auth(radio, sdk::CYW43_AUTH_WPA2_AES_PSK);
            sdk::cyw43_wifi_set_up(radio, SETUP, true, sdk::board_radio_country());
        }
        true
    }

    /// Frames that came since the last call.
    pub fn receive(mut take: impl FnMut(Link, &[u8])) {
        loop {
            let next = RECEIVED.lock().pop_front();
            let Some(Received { link, frame }) = next else {
                return;
            };
            take(link, &frame);
        }
    }

    pub fn send(&self, link: Link, frames: &mut Frames) {
        let network = if link == Link::Setup { SETUP } else { HOME };
        while let Some(frame) = frames.front() {
            if self.works {
                // SAFETY: the pointer and the length are those of the frame. One that gets lost is sent again by TCP.
                unsafe {
                    let data = frame.as_ptr().cast();
                    sdk::cyw43_send_ethernet(driver(), network, frame.len(), data, false);
                }
            }
            frames.sent();
        }
    }
}

// ---- What the driver calls, all of it from `work` or another call above

unsafe extern "C" fn found(_: *mut c_void, result: *const sdk::cyw43_ev_scan_result_t) -> c_int {
    // SAFETY: the driver gives a result that lives as long as this call.
    if let Some(result) = unsafe { result.as_ref() } {
        let name = result.ssid.get(..usize::from(result.ssid_len));
        let mut all = FOUND.lock();
        if all.len() < MOST {
            all.push(WifiNetwork {
                name: String::from_utf8_lossy(name.unwrap_or_default()).into_owned(),
                rssi: i32::from(result.rssi),
                open: result.auth_mode == 0,
            });
        }
    }
    0
}

#[unsafe(no_mangle)]
extern "C" fn cyw43_cb_process_ethernet(
    _: *mut c_void,
    network: c_int,
    length: usize,
    from: *const u8,
) {
    let link = if network == SETUP {
        Link::Setup
    } else {
        Link::Home
    };
    let mut all = RECEIVED.lock();
    if all.len() < WAITING && length > 0 {
        // SAFETY: the driver says where the frame is and how long.
        let frame = unsafe { core::slice::from_raw_parts(from, length) }.into();
        all.push_back(Received { link, frame });
    }
}

fn set_up(network: c_int, up: bool) {
    if network == HOME {
        UP.store(up, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
extern "C" fn cyw43_cb_tcpip_init(_: *mut sdk::cyw43_t, _: c_int) {}
#[unsafe(no_mangle)]
extern "C" fn cyw43_cb_tcpip_deinit(_: *mut sdk::cyw43_t, _: c_int) {}
#[unsafe(no_mangle)]
extern "C" fn cyw43_cb_tcpip_set_link_up(_: *mut sdk::cyw43_t, network: c_int) {
    set_up(network, true);
}

#[unsafe(no_mangle)]
extern "C" fn cyw43_cb_tcpip_set_link_down(_: *mut sdk::cyw43_t, network: c_int) {
    set_up(network, false);
}

/// The driver names it for the frames of lwIP, which the desk does not have.
#[unsafe(no_mangle)]
const extern "C" fn pbuf_copy_partial(_: *const c_void, _: *mut c_void, _: u16, _: u16) -> u16 {
    0
}
