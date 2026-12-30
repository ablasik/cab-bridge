//! A small writer of PDF drawings. Every length is in mm, y goes up.

use std::io::Write as _;

use skrifa::instance::{LocationRef, Size as FontSize};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

use crate::Error;

/// Points in a mm.
const POINTS: f64 = 72.0 / 25.4;
/// Converts a size in points to mm.
pub fn millimetres(points: f64) -> f64 {
    points / POINTS
}

/// Where the handles of a quarter circle lie.
const ROUND: f64 = 0.552_284_75;

/// On the page.
#[derive(Clone, Copy)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// A place on the page, from its lower left corner.
pub const fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

#[derive(Clone, Copy)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy)]
pub enum Fill {
    /// Only the line around it.
    Empty,
    Full,
}

#[derive(Clone, Copy)]
pub enum Weight {
    Plain,
    Bold,
}

/// How a text looks.
#[derive(Clone, Copy)]
pub struct Style {
    /// In points.
    pub size: f64,
    pub weight: Weight,
    pub align: Align,
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Middle,
    Right,
}

/// Arial has the widths of Helvetica, which every reader of PDF brings along.
pub struct Fonts {
    plain: Vec<u8>,
    bold: Vec<u8>,
}

impl Fonts {
    pub fn load() -> Result<Self, Error> {
        let read = |name: &str| {
            let file = format!("/System/Library/Fonts/Supplemental/{name}.ttf");
            std::fs::read(&file).map_err(|e| format!("{file}: {e}"))
        };
        Ok(Self {
            plain: read("Arial")?,
            bold: read("Arial Bold")?,
        })
    }

    fn font(&self, weight: Weight) -> Result<FontRef<'_>, Error> {
        Ok(FontRef::new(match weight {
            Weight::Plain => &self.plain,
            Weight::Bold => &self.bold,
        })?)
    }

    /// In the unit of the size.
    pub fn width(&self, text: &str, size: f64, weight: Weight) -> Result<f64, Error> {
        let font = self.font(weight)?;
        let metrics = font.glyph_metrics(FontSize::new(1000.0), LocationRef::default());
        let one = |c| Some(f64::from(metrics.advance_width(font.charmap().map(c)?)?));
        let all: Option<f64> = text.chars().map(one).sum();
        Ok(all.ok_or_else(|| format!("no letter in the font: {text}"))? * size / 1000.0)
    }
}

/// Letters as shapes.
struct Shapes<'a> {
    lines: &'a mut Vec<String>,
    start: Point,
    scale: f64,
    last: Point,
}

impl Shapes<'_> {
    fn place(&self, x: f32, y: f32) -> Point {
        at(
            self.start.x + f64::from(x) * self.scale,
            self.start.y + f64::from(y) * self.scale,
        )
    }

    fn curve(&mut self, a: Point, b: Point, to: Point) {
        self.lines.push(format!(
            "{:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c",
            a.x, a.y, b.x, b.y, to.x, to.y
        ));
        self.last = to;
    }
}

impl OutlinePen for Shapes<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.last = self.place(x, y);
        let Point { x, y } = self.last;
        self.lines.push(format!("{x:.4} {y:.4} m"));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.last = self.place(x, y);
        let Point { x, y } = self.last;
        self.lines.push(format!("{x:.4} {y:.4} l"));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        let (from, handle, to) = (self.last, self.place(a, b), self.place(x, y));
        let third = |end: Point| {
            at(
                end.x + (handle.x - end.x) * 2.0 / 3.0,
                end.y + (handle.y - end.y) * 2.0 / 3.0,
            )
        };
        self.curve(third(from), third(to), to);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        let (a, b, to) = (self.place(a, b), self.place(c, d), self.place(x, y));
        self.curve(a, b, to);
    }
    fn close(&mut self) {
        self.lines.push("h".to_owned());
    }
}

/// What is drawn on a page.
pub struct Page<'a> {
    fonts: &'a Fonts,
    lines: Vec<String>,
}

impl<'a> Page<'a> {
    pub fn new(fonts: &'a Fonts) -> Self {
        let lines = vec![format!("{POINTS:.6} 0 0 {POINTS:.6} 0 0 cm")];
        Self { fonts, lines }
    }

    fn add(&mut self, line: &str) {
        self.lines.push(line.to_owned());
    }

    /// Everything that `draw` adds is moved and scaled.
    pub fn within<T>(&mut self, to: Point, scale: f64, draw: impl FnOnce(&mut Self) -> T) -> T {
        let Point { x, y } = to;
        self.add(&format!("q {scale:.5} 0 0 {scale:.5} {x:.4} {y:.4} cm"));
        let done = draw(self);
        self.add("Q");
        done
    }

    /// Of a text, in the unit of the size.
    pub fn width(&self, text: &str, size: f64, weight: Weight) -> Result<f64, Error> {
        self.fonts.width(text, size, weight)
    }

    /// Sets the colour of all lines after it: red, green and blue from 0 to 255.
    pub fn color(&mut self, [r, g, b]: [u8; 3]) {
        let part = |v: u8| f64::from(v) / 255.0;
        let color = format!("{:.4} {:.4} {:.4}", part(r), part(g), part(b));
        self.add(&format!("{color} RG"));
    }

    pub fn round_ends(&mut self) {
        self.add("1 J");
    }

    pub fn line(&mut self, width: f64, [x, y, to_x, to_y]: [f64; 4]) {
        self.add(&format!(
            "{width:.4} w {x:.4} {y:.4} m {to_x:.4} {to_y:.4} l S"
        ));
    }

    fn end(fill: Fill) -> &'static str {
        match fill {
            Fill::Empty => "S",
            Fill::Full => "f",
        }
    }

    pub fn rectangle(&mut self, width: f64, [x, y, w, h]: [f64; 4], fill: Fill) {
        let end = Self::end(fill);
        self.add(&format!(
            "{width:.4} w {x:.4} {y:.4} {w:.4} {h:.4} re {end}"
        ));
    }

    /// Part of a circle, in quarters to the left from `first`: 0 is the right side.
    fn quarters(&mut self, [x, y, r]: [f64; 3], first: u8, count: u8) {
        let side = |i: u8| match i % 4 {
            0 => (1.0, 0.0),
            1 => (0.0, 1.0),
            2 => (-1.0, 0.0),
            _ => (0.0, -1.0),
        };
        for i in first..first + count {
            let ((a, b), (c, d)) = (side(i), side(i + 1));
            let on = |u: f64, v: f64| format!("{:.4} {:.4}", x + r * u, y + r * v);
            let (p, q) = (
                on(a + c * ROUND, b + d * ROUND),
                on(c + a * ROUND, d + b * ROUND),
            );
            self.add(&format!("{p} {q} {} c", on(c, d)));
        }
    }

    pub fn circle(&mut self, [x, y, r]: [f64; 3], fill: Fill) {
        self.add(&format!("{:.4} {y:.4} m", x + r));
        self.quarters([x, y, r], 0, 4);
        self.add(Self::end(fill));
    }

    /// The left half of a circle, a letter C.
    pub fn left_half(&mut self, width: f64, [x, y, r]: [f64; 3]) {
        self.add(&format!("{width:.4} w {x:.4} {:.4} m", y + r));
        self.quarters([x, y, r], 1, 2);
        self.add("S");
    }

    pub fn round_rectangle(&mut self, width: f64, [x, y, w, h]: [f64; 4], r: f64) {
        self.add(&format!("{width:.4} w {:.4} {y:.4} m", x + r));
        let corners = [
            (x + w - r, y, x + w - r, y + r, 3),
            (x + w, y + h - r, x + w - r, y + h - r, 0),
            (x + r, y + h, x + r, y + h - r, 1),
            (x, y + r, x + r, y + r, 2),
        ];
        for (to_x, to_y, middle_x, middle_y, first) in corners {
            self.add(&format!("{to_x:.4} {to_y:.4} l"));
            self.quarters([middle_x, middle_y, r], first, 1);
        }
        self.add("s");
    }

    /// Text that can be searched and copied, in points: plain ASCII.
    pub fn text(&mut self, place: Point, text: &str, style: Style) -> Result<(), Error> {
        if !text.is_ascii() {
            return Err(format!("not plain ASCII: {text}").into());
        }
        let size = style.size / POINTS;
        let width = self.fonts.width(text, size, style.weight)?;
        let x = match style.align {
            Align::Left => place.x,
            Align::Middle => place.x - width / 2.0,
            Align::Right => place.x - width,
        };
        let text = text
            .replace('\\', r"\\")
            .replace('(', r"\(")
            .replace(')', r"\)");
        let font = match style.weight {
            Weight::Plain => "A",
            Weight::Bold => "B",
        };
        self.add(&format!(
            "BT /{font} {size:.4} Tf {x:.4} {:.4} Td ({text}) Tj ET",
            place.y
        ));
        Ok(())
    }

    /// Text as shapes, with every letter that Arial has. The size is in mm.
    pub fn shapes(
        &mut self,
        place: Point,
        text: &str,
        size: f64,
        weight: Weight,
    ) -> Result<(), Error> {
        let font = self.fonts.font(weight)?;
        let (outlines, letters) = (font.outline_glyphs(), font.charmap());
        let units = f64::from(
            font.metrics(FontSize::unscaled(), LocationRef::default())
                .units_per_em,
        );
        let mut x = place.x;
        for c in text.chars() {
            let glyph = letters.map(c).ok_or_else(|| format!("no letter {c:?}"))?;
            let mut pen = Shapes {
                lines: &mut self.lines,
                start: at(x, place.y),
                scale: size / units,
                last: at(0.0, 0.0),
            };
            let settings = DrawSettings::unhinted(FontSize::unscaled(), LocationRef::default());
            let outline = outlines.get(glyph).ok_or("no outline")?;
            outline
                .draw(settings, &mut pen)
                .map_err(|e| e.to_string())?;
            x += self.fonts.width(&c.to_string(), size, weight)?;
        }
        self.add("f");
        Ok(())
    }
}

fn utf16(text: &str) -> String {
    let letters = text.encode_utf16().map(|u| format!("{u:04X}"));
    format!("<FEFF{}>", letters.collect::<String>())
}

/// The file. The same drawing always gives the same bytes. The size is in mm.
pub fn file(title: &str, author: &str, size: Size, pages: &[Page]) -> Result<Vec<u8>, Error> {
    let first = 6;
    let kids: Vec<_> = (0..pages.len())
        .map(|i| format!("{} 0 R", first + 2 * i))
        .collect();
    let font = |name: &str| {
        format!("<</Type/Font/Subtype/Type1/BaseFont/{name}/Encoding/WinAnsiEncoding>>")
    };
    let mut objects = vec![
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        format!(
            "<</Type/Pages/Count {}/Kids[{}]>>",
            pages.len(),
            kids.join(" ")
        ),
        font("Helvetica"),
        font("Helvetica-Bold"),
        format!("<</Title{}/Author{}>>", utf16(title), utf16(author)),
    ];
    for (i, page) in pages.iter().enumerate() {
        objects.push(format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {:.3} {:.3}]/Resources<</Font<</A 3 0 R/B 4 0 R>>>>/Contents {} 0 R>>",
            size.width * POINTS,
            size.height * POINTS,
            first + 2 * i + 1
        ));
        let drawn = page.lines.join("\n") + "\n";
        let length = drawn.len();
        objects.push(format!("<</Length {length}>>\nstream\n{drawn}endstream"));
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut places = vec![];
    for (i, object) in objects.iter().enumerate() {
        places.push(format!("{:010} 00000 n \n", out.len()));
        writeln!(out, "{} 0 obj\n{object}\nendobj", i + 1)?;
    }
    let (start, count, places) = (out.len(), objects.len() + 1, places.concat());
    write!(
        out,
        "xref\n0 {count}\n0000000000 65535 f \n{places}trailer\n<</Size {count}/Root 1 0 R/Info 5 0 R>>\nstartxref\n{start}\n%%EOF\n"
    )?;
    Ok(out)
}
