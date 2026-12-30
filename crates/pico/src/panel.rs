//! The display, an ST7796S on SPI1. The picture goes out by DMA while core 0 does other things.

use crate::pins::{self, wait_micros};
use crate::sdk;
use alloc::boxed::Box;
use dragon_bridge_firmware::hardware::desk;
use dragon_bridge_firmware::picture::{Area, BUFFER};

/// The ST7796S takes one bit every 66 ns.
const SPEED_HZ: u32 = 15_000_000;

struct Step {
    command: u8,
    data: &'static [u8],
    /// Until it can hear the next one.
    wait_ms: u64,
}

const fn step(command: u8, data: &'static [u8]) -> Step {
    Step {
        command,
        data,
        wait_ms: 0,
    }
}

const fn slow(command: u8) -> Step {
    Step {
        command,
        data: &[],
        wait_ms: 150,
    }
}

const COLUMNS: u8 = 0x2A;
const ROWS: u8 = 0x2B;
const PICTURE: u8 = 0x2C;

/// As the maker of the display gives it.
const START: [Step; 15] = [
    slow(0x01), // reset
    step(0xF0, &[0xC3]),
    step(0xF0, &[0x96]), // the next ones are open now
    step(0xC5, &[0x1C]), // contrast
    step(0x3A, &[0x55]), // 16 bits for a pixel
    step(0xB0, &[0x80]),
    step(0xB4, &[0x00]),
    step(0xB6, &[0x80, 0x02, 0x3B]),
    step(0xB7, &[0xC6]),
    step(0xF0, &[0x69]),
    step(0xF0, &[0x3C]), // and closed again
    slow(0x11),          // awake
    step(0x21, &[]),     // this glass shows every colour the other way round
    step(0x36, &[0x28]), // lying, blue first
    slow(0x29),          // on
];

pub struct Panel {
    spi: *mut sdk::spi_inst_t,
    channel: u32,
    part: Box<[u16; BUFFER]>,
    /// The last part may still be on its way.
    busy: bool,
}

impl Panel {
    pub fn new() -> Self {
        // SAFETY: SPI1 belongs to the display.
        let spi = unsafe { sdk::board_spi() };
        pins::output(desk::SCREEN_SELECT, true);
        pins::output(desk::SCREEN_DATA, true);
        for pin in [desk::SCREEN_CLOCK, desk::SCREEN_OUT, desk::CARD_OUT] {
            pins::use_for(pin, sdk::gpio_function_rp2350::GPIO_FUNC_SPI);
        }
        // SAFETY: as above. The channel is claimed once and never given back.
        let channel = unsafe {
            sdk::gpio_pull_up(u32::from(desk::CARD_OUT.0));
            sdk::spi_init(spi, SPEED_HZ);
            let channel = sdk::dma_claim_unused_channel(true);
            u32::try_from(channel).unwrap_or(0)
        };
        let mut panel = Self {
            spi,
            channel,
            part: Box::new([0; BUFFER]),
            busy: false,
        };
        for Step {
            command,
            data,
            wait_ms,
        } in &START
        {
            pins::set(desk::SCREEN_SELECT, false);
            panel.command(*command, data);
            pins::set(desk::SCREEN_SELECT, true);
            wait_micros(wait_ms * 1000);
        }
        panel
    }

    fn write(&mut self, data: &[u8]) {
        // SAFETY: the pointer and the length are those of the slice.
        unsafe { sdk::spi_write_blocking(self.spi, data.as_ptr(), data.len()) };
    }

    fn command(&mut self, command: u8, data: &[u8]) {
        pins::set(desk::SCREEN_DATA, false);
        self.write(&[command]);
        pins::set(desk::SCREEN_DATA, true);
        self.write(data);
    }

    /// Room for the next part, once the last one is out.
    pub fn part(&mut self) -> Option<&mut [u16; BUFFER]> {
        if self.busy {
            // SAFETY: a channel and an SPI of our own.
            let moves =
                unsafe { sdk::dma_channel_is_busy(self.channel) || sdk::spi_is_busy(self.spi) };
            if moves {
                return None;
            }
            pins::set(desk::SCREEN_SELECT, true);
            self.busy = false;
        }
        Some(&mut self.part)
    }

    pub fn send(&mut self, area: Area) {
        let ends = |from: usize, length: usize| {
            let place = |at: usize| u16::try_from(at).unwrap_or(0).to_be_bytes();
            let [a, b] = place(from);
            let [c, d] = place(from + length - 1);
            [a, b, c, d]
        };
        pins::set(desk::SCREEN_SELECT, false);
        self.command(COLUMNS, &ends(area.x, area.w));
        self.command(ROWS, &ends(area.y, area.h));
        self.command(PICTURE, &[]);
        let bytes = size_of::<u16>() * (area.w * area.h).min(BUFFER);
        // SAFETY: the part stays where it is, and nobody writes to it before `part` has seen the end.
        unsafe {
            // Nobody reads what the display sends back.
            let mut config = sdk::dma_channel_get_default_config(self.channel);
            let size = sdk::dma_channel_transfer_size::DMA_SIZE_8;
            sdk::channel_config_set_transfer_data_size(&raw mut config, size);
            sdk::channel_config_set_dreq(&raw mut config, sdk::spi_get_dreq(self.spi, true));
            sdk::dma_channel_configure(
                self.channel,
                &raw const config,
                (&raw mut (*sdk::spi_get_hw(self.spi)).dr).cast(),
                self.part.as_ptr().cast(),
                u32::try_from(bytes).unwrap_or(0),
                true,
            );
        }
        self.busy = true;
    }
}
