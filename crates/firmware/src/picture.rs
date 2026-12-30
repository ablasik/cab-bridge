//! Finds the parts of a picture that changed, so that only they go to the display.

use alloc::vec;
use alloc::vec::Vec;
use core::num::NonZeroU32;

pub const WIDTH: usize = 480;
pub const HEIGHT: usize = 320;
/// The picture is cut into tiles, each about a letter.
const TILE_W: usize = 16;
const TILE_H: usize = 8;
const COLUMNS: usize = WIDTH / TILE_W;
const ROWS: usize = HEIGHT / TILE_H;
/// Pixels of the largest area: one row of tiles.
pub const BUFFER: usize = WIDTH * TILE_H;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

#[derive(Debug, Clone, Copy, Default)]
struct Tile {
    /// A checksum of what the display shows. None until the first send.
    sent: Option<NonZeroU32>,
    changed: bool,
}

#[derive(Debug, Clone)]
pub struct ChangedTiles {
    tiles: Vec<[Tile; COLUMNS]>,
    row: usize,
}

impl Default for ChangedTiles {
    fn default() -> Self {
        Self {
            tiles: vec![[Tile::default(); COLUMNS]; ROWS],
            row: 0,
        }
    }
}

/// Pixels of one line of an area.
fn pixels(picture: &[u16], x: usize, y: usize, w: usize) -> &[u16] {
    let from = y * WIDTH + x;
    picture.get(from..from + w).unwrap_or_default()
}

fn sum(picture: &[u16], row: usize, column: usize) -> NonZeroU32 {
    let lines = (0..TILE_H).map(|y| pixels(picture, column * TILE_W, row * TILE_H + y, TILE_W));
    let pairs = lines.flat_map(|line| line.as_chunks::<2>().0);
    let sum = pairs.fold(2_166_136_261, |sum: u32, [a, b]| {
        (sum ^ (u32::from(*a) | u32::from(*b) << 16)).wrapping_mul(16_777_619)
    });
    NonZeroU32::new(sum).unwrap_or(NonZeroU32::MIN)
}

impl ChangedTiles {
    /// Look at a new picture. It should stay as it is until `next` has given out every area, or the display shows parts of
    /// two.
    pub fn scan(&mut self, picture: &[u16]) {
        self.row = 0;
        for (r, row) in self.tiles.iter_mut().enumerate() {
            for (c, tile) in row.iter_mut().enumerate() {
                tile.changed = tile.sent != Some(sum(picture, r, c));
            }
        }
    }

    /// The next changed area, from the top, with its pixels one after the other in `out`. Nothing when all are done.
    pub fn next(&mut self, picture: &[u16], out: &mut [u16; BUFFER]) -> Option<Area> {
        let rows = self.tiles.iter().enumerate().skip(self.row);
        let (row, first, end) = rows.into_iter().find_map(|(r, row)| {
            let first = row.iter().position(|tile| tile.changed)?;
            let run = row.iter().skip(first).take_while(|tile| tile.changed);
            Some((r, first, first + run.count()))
        })?;
        self.row = row;
        let w = (end - first) * TILE_W;
        let most = BUFFER / (TILE_H * w);
        let mut rows = 0;
        for (r, tiles) in self.tiles.iter_mut().enumerate().skip(row).take(most) {
            let tiles = tiles.get_mut(first..end)?;
            if !tiles.iter().all(|tile| tile.changed) {
                break;
            }
            for (c, tile) in (first..).zip(tiles) {
                // The checksum of what goes out now, not of what `scan` saw.
                tile.sent = Some(sum(picture, r, c));
                tile.changed = false;
            }
            rows += 1;
        }
        let area = Area {
            x: first * TILE_W,
            y: row * TILE_H,
            w,
            h: rows * TILE_H,
        };
        for (to, y) in out.chunks_exact_mut(w).zip(area.y..area.y + area.h) {
            to.copy_from_slice(pixels(picture, area.x, y, w));
        }
        Some(area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The display as the panel sees it: areas are written into it one after the other.
    struct Panel {
        pixels: Vec<u16>,
        shown: Vec<u16>,
        tiles: ChangedTiles,
    }

    impl Panel {
        fn new() -> Self {
            Self {
                pixels: vec![0; WIDTH * HEIGHT],
                shown: vec![1; WIDTH * HEIGHT],
                tiles: ChangedTiles::default(),
            }
        }

        fn fill(&mut self, area: Area, color: u16) {
            for y in area.y..area.y + area.h {
                self.pixels[y * WIDTH + area.x..][..area.w].fill(color);
            }
        }

        fn rest(&mut self) -> usize {
            let mut part = [0; BUFFER];
            let mut bits = 0;
            while let Some(a) = self.tiles.next(&self.pixels, &mut part) {
                assert!(
                    a.w * a.h > 0
                        && a.w * a.h <= BUFFER
                        && a.x + a.w <= WIDTH
                        && a.y + a.h <= HEIGHT
                );
                for (line, y) in part.chunks(a.w).zip(a.y..a.y + a.h) {
                    self.shown[y * WIDTH + a.x..][..a.w].copy_from_slice(line);
                }
                bits += 11 * 8 + 16 * a.w * a.h;
            }
            bits
        }

        /// Sends the picture and returns the milliseconds this takes with 15 MHz: 11 bytes to set the window and 16 bits for
        /// each pixel.
        fn send(&mut self) -> f64 {
            self.tiles.scan(&self.pixels);
            let bits = self.rest();
            assert_eq!(self.shown, self.pixels);
            f64::from(u32::try_from(bits).unwrap()) / 15000.0
        }
    }

    #[test]
    fn only_what_changed_goes_out() {
        let mut panel = Panel::new();
        let whole = panel.send();
        assert!(whole > 163.0 && whole < 166.0, "{whole}");
        assert!(panel.send() <= 0.0);
        for at in [0, 479, 480 * 319, 480 * 320 - 1, 480 * 100 + 241] {
            panel.pixels[at] ^= 0x0101;
            let one = panel.send();
            assert!(one > 0.0 && one < 0.2, "{one}");
        }
        // The selection moves by one row, with the scroll thumb and the position counter.
        for (x, y, w, h, color) in [
            (8, 34, 456, 34, 1),
            (8, 70, 456, 34, 2),
            (471, 34, 4, 90, 1),
            (382, 296, 84, 20, 1),
        ] {
            panel.fill(Area { x, y, w, h }, color);
        }
        assert!(panel.send() < 55.0);
    }

    #[test]
    fn random_pictures_arrive_whole() {
        let mut panel = Panel::new();
        let mut seed = 1_u32;
        let mut random = |below: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            usize::try_from(seed >> 8).unwrap() % below
        };
        for _ in 0..200 {
            for _ in 0..=random(6) {
                let (x, y) = (random(WIDTH), random(HEIGHT));
                let (w, h) = (1 + random(WIDTH - x), 1 + random(HEIGHT - y));
                let color = u16::try_from(random(65536)).unwrap();
                panel.fill(Area { x, y, w, h }, color);
            }
            panel.send();
        }
    }

    /// The picture is cleared while tiles are still waiting, and drawn again as it was: nothing stays black on the panel.
    #[test]
    fn a_picture_that_changes_on_its_way_is_sent_again() {
        let mut panel = Panel::new();
        let all = Area {
            x: 0,
            y: 0,
            w: WIDTH,
            h: HEIGHT,
        };
        panel.fill(all, 7);
        panel.tiles.scan(&panel.pixels);
        panel.fill(all, 0);
        panel.rest();
        panel.fill(all, 7);
        panel.send();
    }
}
