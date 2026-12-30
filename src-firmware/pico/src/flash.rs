//! The two copies of the settings.

use crate::{sdk, vigil};
use dragon_bridge_firmware::platform::Slot;
use dragon_bridge_firmware::settings::{Image, SIZE};

const SECTOR: u32 = sdk::FLASH_SECTOR_SIZE;
const _: () = assert!(
    SIZE.is_multiple_of(sdk::FLASH_PAGE_SIZE as usize) && SIZE <= SECTOR as usize,
    "the flash is written in pages and erased in sectors"
);

/// From the start of the flash. The last sector is not used: the update file for the RP2350 may erase it (RP2350-E10).
/// `cargo tool firmware` checks that the program ends before.
fn place(slot: Slot) -> u32 {
    let sectors = match slot {
        Slot::First => 3,
        Slot::Second => 2,
    };
    // SAFETY: a constant of the board.
    unsafe { sdk::board_flash_size() - sectors * SECTOR }
}

pub fn load(slot: Slot) -> Image {
    // SAFETY: the flash can be read there. It is written only by core 0, which is here.
    unsafe {
        let from = sdk::board_flash().add(place(slot) as usize);
        from.cast::<Image>().read_volatile()
    }
}

pub fn store(slot: Slot, image: &Image) -> bool {
    let from = place(slot);
    // SAFETY: a sector of the settings, and nobody reads the flash meanwhile. The image is in RAM.
    vigil::while_core1_stands(|| unsafe {
        sdk::flash_range_erase(from, SECTOR as usize);
        sdk::flash_range_program(from, image.as_ptr(), image.len());
    });
    load(slot) == *image
}
