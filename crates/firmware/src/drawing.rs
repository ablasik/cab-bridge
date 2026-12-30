//! Drawing into the picture of the display. Colours are in the byte order of the panel, so the picture goes out as it is.

use crate::assets::{COVERAGE, FONT_16, FONT_19, FONT_22, FONT_26, FONT_32, FONT_48};
use crate::config::Theme;
use crate::picture::{HEIGHT, WIDTH};
use crate::text::{POLISH, POLISH_LETTERS, glyphs};
use crate::whole;
use alloc::vec::Vec;
use cab_bridge_brand::{DARK, LIGHT, Palette};

/// RGB565, high byte first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(u16);

impl Color {
    /// From 0xRRGGBB.
    pub const fn rgb(c: u32) -> Self {
        let [blue, green, red, _] = c.to_le_bytes();
        let (red, green, blue) = (red as u16 >> 3, green as u16 >> 2, blue as u16 >> 3);
        Self((red << 11 | green << 5 | blue).to_be())
    }

    /// Mixes `a` parts of 15 of `over` into this colour, without a second picture.
    fn blend(self, over: Self, a: u8) -> Self {
        /// Green in the upper half, red and blue in the lower one, each with room to grow.
        const CHANNELS: u32 = 0x07E0_F81F;
        if a >= 15 {
            return over;
        }
        let spread = |color: Self| {
            let color = u32::from(u16::from_be(color.0));
            (color | color << 16) & CHANNELS
        };
        let a = u32::from(a);
        let mixed = (spread(self) * (16 - a) + spread(over) * a) >> 4 & CHANNELS;
        let [low, high] = [mixed & 0xFFFF, mixed >> 16];
        Self(u16::try_from(low | high).unwrap_or(0).to_be())
    }
}

/// Red, green and blue of a pixel, for the copies of the picture on a computer.
pub fn channels(pixel: u16) -> [u8; 3] {
    let pixel = u16::from_be(pixel);
    let scaled = |value: u16, most: u16| u8::try_from(value * 255 / most).unwrap_or(u8::MAX);
    [
        scaled(pixel >> 11, 31),
        scaled(pixel >> 5 & 63, 63),
        scaled(pixel & 31, 31),
    ]
}

pub const BLACK: Color = Color::rgb(0);
pub const WHITE: Color = Color::rgb(0xFF_FFFF);

/// The colours of one theme.
#[derive(Debug, PartialEq, Eq)]
pub struct Look {
    pub paper: Color,
    /// A card, and the bar with the pages.
    pub surface: Color,
    pub border: Color,
    /// The chosen card.
    pub focus: Color,
    /// What is live or chosen on the desk, as an area or a line.
    pub accent: Color,
    pub on_accent: Color,
    /// The same colour, as a text or an icon.
    pub live: Color,
    pub ink: Color,
    pub secondary: Color,
    pub quiet: Color,
    pub warning: Color,
    pub danger: Color,
    pub on_danger: Color,
    pub success: Color,
}

impl Look {
    const fn new(p: &Palette, live: u32) -> Self {
        Self {
            paper: Color::rgb(p.page),
            surface: Color::rgb(p.card),
            border: Color::rgb(p.line),
            focus: Color::rgb(p.chosen),
            accent: Color::rgb(p.live),
            on_accent: Color::rgb(p.on_live),
            live: Color::rgb(live),
            ink: Color::rgb(p.ink),
            secondary: Color::rgb(p.dim),
            quiet: Color::rgb(p.edge),
            warning: Color::rgb(p.warning),
            danger: Color::rgb(p.danger),
            on_danger: Color::rgb(p.page),
            success: Color::rgb(p.success),
        }
    }

    pub const fn of(theme: Theme) -> &'static Self {
        static NIGHT: Look = Look::new(&DARK, DARK.live);
        // Amber letters cannot be read on white.
        static DAY: Look = Look::new(&LIGHT, LIGHT.warning);
        match theme {
            Theme::Dark => &NIGHT,
            Theme::Light => &DAY,
        }
    }
}

/// A letter or an icon: four bits for each pixel, two in a byte.
#[derive(Debug, Clone, Copy)]
pub struct Mask {
    /// Where its coverage starts, in `COVERAGE`.
    pub offset: usize,
    pub w: u8,
    pub h: u8,
    /// Where it sits from the pen, and how far the pen moves.
    pub x: i8,
    pub y: i8,
    pub advance: u8,
}

/// ASCII from the space on, a place holder, then the Polish letters.
#[derive(Debug)]
pub struct Font(pub [Mask; 96 + POLISH_LETTERS.len()]);

impl Font {
    fn mask(&self, glyph: u8) -> &Mask {
        const UNKNOWN: u8 = b'?' - b' ';
        let Self([first, ..]) = self;
        let place = glyph.checked_sub(b' ').unwrap_or(UNKNOWN);
        let known = self.0.get(usize::from(place));
        known
            .or_else(|| self.0.get(usize::from(UNKNOWN)))
            .unwrap_or(first)
    }

    fn width(&self, text: &[u8]) -> i32 {
        let letters = text.iter().map(|c| i32::from(self.mask(*c).advance));
        letters.sum()
    }
}

/// From the smallest to the largest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    S16,
    S19,
    S22,
    S26,
    S32,
    S48,
}

impl Size {
    fn font(self) -> &'static Font {
        match self {
            Self::S16 => &FONT_16,
            Self::S19 => &FONT_19,
            Self::S22 => &FONT_22,
            Self::S26 => &FONT_26,
            Self::S32 => &FONT_32,
            Self::S48 => &FONT_48,
        }
    }

    const fn smaller(self) -> Option<Self> {
        match self {
            Self::S16 => None,
            Self::S19 => Some(Self::S16),
            Self::S22 => Some(Self::S19),
            Self::S26 => Some(Self::S22),
            Self::S32 => Some(Self::S26),
            Self::S48 => Some(Self::S32),
        }
    }
}

#[derive(Debug)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    /// In the byte order of the panel.
    pub pixels: &'static [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub const fn area(x: i32, y: i32, w: i32, h: i32) -> Area {
    Area { x, y, w, h }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Middle,
    Right,
}

/// Where and how a text stands. It gets smaller, and then shorter, until it fits.
#[derive(Debug, Clone, Copy)]
pub struct Label {
    /// Left edge of its space.
    pub x: i32,
    /// Middle of the line.
    pub y: i32,
    pub space: i32,
    pub size: Size,
    pub color: Color,
    pub align: Align,
}

pub const fn label(x: i32, y: i32, space: i32, size: Size, color: Color) -> Label {
    Label {
        x,
        y,
        space,
        size,
        color,
        align: Align::Left,
    }
}

impl Label {
    #[must_use]
    pub const fn right(self) -> Self {
        Self {
            align: Align::Right,
            ..self
        }
    }

    #[must_use]
    pub const fn middle(self) -> Self {
        Self {
            align: Align::Middle,
            ..self
        }
    }
}

/// A text as it was drawn, for the tests that read the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub x: i32,
    pub y: i32,
    pub text: Vec<u8>,
}

/// Follows what is written on the screen. The Pico has none.
#[derive(Debug, Clone, Default)]
pub struct Trace(Option<Vec<Written>>);

pub struct Canvas {
    pixels: Vec<u16>,
    trace: Trace,
    /// The lines that can be drawn on: a list goes on above and below its place.
    lines: core::ops::Range<usize>,
    look: &'static Look,
}

/// The part of `from..from + length` that lies within `0..end`.
fn clip(from: i32, length: i32, end: usize) -> core::ops::Range<usize> {
    let inside = |at: i32| usize::try_from(at).unwrap_or(0).min(end);
    inside(from)..inside(from.saturating_add(length))
}

impl Canvas {
    /// Nothing when there is no memory for the picture.
    pub fn new() -> Option<Self> {
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(WIDTH * HEIGHT).ok()?;
        pixels.resize(WIDTH * HEIGHT, BLACK.0);
        Some(Self {
            pixels,
            trace: Trace::default(),
            lines: 0..HEIGHT,
            look: Look::of(Theme::Dark),
        })
    }

    /// Draws only between two lines, until [`Self::everywhere`].
    pub fn between(&mut self, top: i32, end: i32) {
        self.lines = clip(top, end - top, HEIGHT);
    }

    pub fn everywhere(&mut self) {
        self.lines = 0..HEIGHT;
    }

    /// The part of `from..from + length` that can be drawn on.
    fn rows(&self, from: i32, length: i32) -> core::ops::Range<usize> {
        let rows = clip(from, length, self.lines.end);
        rows.start.max(self.lines.start)..rows.end
    }

    pub fn follow(&mut self) {
        self.trace.0 = Some(Vec::new());
    }

    /// Only for the tests: records a text the driver would see.
    pub fn note(&mut self, text: &str, x: i32, y: i32) {
        if let Some(written) = &mut self.trace.0 {
            let text = text.as_bytes().to_vec();
            written.push(Written { x, y, text });
        }
    }

    pub fn written(&self) -> &[Written] {
        self.trace.0.as_deref().unwrap_or_default()
    }

    pub fn pixels(&self) -> &[u16] {
        &self.pixels
    }

    fn line(&mut self, y: usize, x: core::ops::Range<usize>) -> &mut [u16] {
        let start = y * WIDTH;
        let line = start + x.start..start + x.end;
        self.pixels.get_mut(line).unwrap_or_default()
    }

    pub fn fill(&mut self, Area { x, y, w, h }: Area, color: Color) {
        let columns = clip(x, w, WIDTH);
        for line in self.rows(y, h) {
            self.line(line, columns.clone()).fill(color.0);
        }
        if let Some(written) = &mut self.trace.0 {
            let lines = self.lines.clone();
            let line = |y: i32| usize::try_from(y).is_ok_and(|y| lines.contains(&y));
            let inside = |at: i32, from: i32, length: i32| (from..from + length).contains(&at);
            let gone =
                |text: &Written| inside(text.x, x, w) && inside(text.y, y, h) && line(text.y);
            written.retain(|text| !gone(text));
        }
    }

    pub fn dot(&mut self, x: i32, y: i32, color: Color) {
        for line in self.rows(y, 1) {
            self.line(line, clip(x, 1, WIDTH)).fill(color.0);
        }
    }

    /// With round corners.
    pub fn round(&mut self, Area { x, y, w, h }: Area, radius: i32, color: Color) {
        let radius = radius.min(w / 2).min(h / 2);
        self.fill(area(x, y + radius, w, h - 2 * radius), color);
        for line in 0..radius {
            // How far the middle of a pixel is from the middle of the circle.
            let far = |step: i32| (radius - step) as f32 - 0.5;
            // The pixels on the edge are mixed with what is below them, in 15 steps.
            let covered = |step: i32| {
                let distance = libm::hypotf(far(step), far(line));
                whole(((radius as f32 - distance + 0.5) * 15.0).clamp(0.0, 15.0))
            };
            let full = (0..radius).find(|step| covered(*step) == 15);
            let cut = full.unwrap_or(radius);
            for y in [y + line, y + h - 1 - line] {
                self.fill(area(x + cut, y, w - 2 * cut, 1), color);
                for step in 0..cut {
                    let part = u8::try_from(covered(step)).unwrap_or(0);
                    self.mix(x + step, y, color, part);
                    self.mix(x + w - 1 - step, y, color, part);
                }
            }
        }
    }

    /// Mixes `part` of 15 parts of a colour into a pixel.
    fn mix(&mut self, x: i32, y: i32, color: Color, part: u8) {
        if part == 0 {
            return;
        }
        for line in self.rows(y, 1) {
            for pixel in self.line(line, clip(x, 1, WIDTH)) {
                *pixel = Color(*pixel).blend(color, part).0;
            }
        }
    }

    /// Draws a switch of a setting. `y` is the middle.
    pub fn switch(&mut self, x: i32, y: i32, on: bool) {
        let look = self.look;
        let back = if on { look.accent } else { look.quiet };
        self.round(area(x, y - 11, 40, 22), 11, back);
        let knob = if on { x + 21 } else { x + 3 };
        self.round(area(knob, y - 8, 16, 16), 8, look.surface);
    }

    pub fn draw(&mut self, shape: &Mask, x: i32, y: i32, color: Color) {
        let (w, h) = (usize::from(shape.w), usize::from(shape.h));
        let columns = clip(x, w.try_into().unwrap_or(0), WIDTH);
        let skipped = usize::try_from(-x).unwrap_or(0);
        for (row, line) in (0..h).zip(y..) {
            let Some(line) = usize::try_from(line)
                .ok()
                .filter(|line| self.lines.contains(line))
            else {
                continue;
            };
            let pixels = self.line(line, columns.clone());
            for (n, pixel) in (row * w + skipped..).zip(pixels) {
                let pair = COVERAGE.get(shape.offset + n / 2).copied().unwrap_or(0);
                let a = if n % 2 == 0 { pair >> 4 } else { pair & 15 };
                if a > 0 {
                    *pixel = Color(*pixel).blend(color, a).0;
                }
            }
        }
    }

    pub const fn look(&self) -> &'static Look {
        self.look
    }

    pub const fn use_theme(&mut self, theme: Theme) {
        self.look = Look::of(theme);
    }

    /// How wide a text is in this size.
    pub fn width(text: &[u8], size: Size) -> i32 {
        size.font().width(text)
    }

    pub fn text(&mut self, text: &str, label: &Label) {
        self.glyphs(&glyphs::<96>(text), label);
    }

    pub fn glyphs(&mut self, text: &[u8], label: &Label) {
        let mut text: heapless::Vec<u8, 96> = text.iter().copied().take(96).collect();
        let mut size = label.size;
        while size.font().width(&text) > label.space
            && let Some(smaller) = size.smaller()
        {
            size = smaller;
        }
        let font = size.font();
        if font.width(&text) > label.space {
            let dots = 3 * i32::from(font.mask(b'.').advance);
            while font.width(&text) + dots > label.space && text.pop().is_some() {}
            text.truncate(93);
            text.extend(*b"...");
        }
        let rest = label.space - font.width(&text);
        let mut x = label.x
            + match label.align {
                Align::Left => 0,
                Align::Middle => rest / 2,
                Align::Right => rest,
            };
        let shown = !self.rows(label.y, 1).is_empty();
        if let Some(written) = self.trace.0.as_mut().filter(|_| shown) {
            let text = text.to_vec();
            written.push(Written {
                x,
                y: label.y,
                text,
            });
        }
        let baseline = label.y + i32::from(font.mask(b'H').h) / 2;
        for glyph in &text {
            let mask = font.mask(*glyph);
            let (left, top) = (x + i32::from(mask.x), baseline + i32::from(mask.y));
            self.draw(mask, left, top, label.color);
            x += i32::from(mask.advance);
        }
    }

    pub fn picture(&mut self, picture: &Picture, x: usize, y: usize) {
        let lines = picture.pixels.chunks_exact(picture.w * 2);
        for (line, y) in lines.zip(y..HEIGHT) {
            let pixels = self.line(y, x..(x + picture.w).min(WIDTH));
            for (to, from) in pixels.iter_mut().zip(line.as_chunks::<2>().0) {
                *to = u16::from_ne_bytes(*from);
            }
        }
    }
}

const _: () = assert!(POLISH as usize == 32 + 96);

#[cfg(test)]
mod tests {
    use super::*;

    fn differs(canvas: &Canvas, x: usize, y: usize) -> bool {
        canvas.pixels()[y * WIDTH + x] != BLACK.0
    }

    #[test]
    fn colours_are_in_the_order_of_the_panel() {
        assert_eq!(Color::rgb(0xFF_0000).0.to_ne_bytes(), [0xF8, 0x00]);
        assert_eq!(Color::rgb(0x00_FF00).0.to_ne_bytes(), [0x07, 0xE0]);
        assert_eq!(BLACK.blend(WHITE, 15), WHITE);
        assert_eq!(WHITE.blend(WHITE, 7), WHITE);
        assert_eq!(BLACK.blend(WHITE, 8).0.to_be(), 0x7BEF);
    }

    #[test]
    fn nothing_is_drawn_outside() {
        let mut canvas = Canvas::new().unwrap();
        for (x, y) in [(-30, -30), (-5, 100), (470, 310), (900, 900)] {
            canvas.round(area(x, y, 40, 40), 9, WHITE);
            canvas.text("Wy", &label(x, y, 100, Size::S48, WHITE));
        }
        assert!(differs(&canvas, 0, 110) && differs(&canvas, 479, 319));
        assert!(!differs(&canvas, 100, 100));
    }

    #[test]
    fn a_long_text_gets_smaller_and_then_shorter() {
        let mut canvas = Canvas::new().unwrap();
        canvas.follow();
        let narrow = label(0, 100, 60, Size::S48, WHITE);
        canvas.text("Zażółć gęślą jaźń", &narrow);
        canvas.text("Hej", &label(0, 200, 60, Size::S48, WHITE).right());
        let [long, short] = canvas.written() else {
            panic!("two texts");
        };
        assert!(long.text.ends_with(b"...") && FONT_16.width(&long.text) <= 60);
        assert_eq!(short.text, b"Hej");
        assert!(short.x > 0);
        canvas.fill(area(0, 0, 480, 150), BLACK);
        assert_eq!(canvas.written().len(), 1);
    }

    #[test]
    fn a_round_box_has_no_corners() {
        let mut canvas = Canvas::new().unwrap();
        canvas.round(area(10, 10, 40, 30), 9, WHITE);
        assert!(!differs(&canvas, 10, 10) && !differs(&canvas, 49, 39));
        assert!(differs(&canvas, 19, 10) && differs(&canvas, 10, 19) && differs(&canvas, 49, 25));
    }
}
