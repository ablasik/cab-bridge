//! The printed look of a board from the files the maker gets: copper under black solder mask, tinned pads, white print,
//! all holes left open. Both sides, each seen from above that side.

use crate::Error;
use crate::boards::{Drill, Face, Look, Name, pcb};
use geo::{Area, BoundingRect, Coord, Euclidean, Length, MultiPolygon, Polygon};
use image::imageops::{FilterType, flip_horizontal, resize};
use image::{ImageFormat, RgbaImage};
use resvg::tiny_skia::{Color, FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// Drawn larger by this and then scaled down.
const FINE: u32 = 2;
const MASK: [u8; 3] = [18, 19, 22];
const COVERED: [u8; 3] = [33, 35, 40];
const TIN: [u8; 3] = [201, 204, 208];
const BARE: [u8; 3] = [112, 98, 62];
const WHITE: [u8; 3] = [236, 236, 232];

pub struct Print {
    /// PNG files.
    pub top: Vec<u8>,
    pub bottom: Vec<u8>,
    /// mm²
    pub area: f64,
    /// SolidCraft reads holes below 0.5 mm as a sketch and leaves them closed: x, y, diameter.
    pub small: Vec<[f64; 3]>,
}

/// The picture of a layer: a pixel is part of it or not.
struct Sheet {
    width: u32,
    height: u32,
    to: Transform,
}

impl Sheet {
    fn blank(&self) -> Result<Pixmap, Error> {
        Ok(Pixmap::new(self.width, self.height).ok_or("a board without a size")?)
    }

    fn paint() -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color(Color::WHITE);
        paint.anti_alias = false;
        paint
    }

    #[expect(clippy::cast_possible_truncation, reason = "pixels")]
    fn fill(&self, shapes: &[Polygon]) -> Result<Pixmap, Error> {
        let mut out = self.blank()?;
        let mut path = PathBuilder::new();
        for shape in shapes {
            for ring in std::iter::once(shape.exterior()).chain(shape.interiors()) {
                for (i, Coord { x, y }) in ring.coords().enumerate() {
                    if i == 0 {
                        path.move_to(*x as f32, *y as f32);
                    } else {
                        path.line_to(*x as f32, *y as f32);
                    }
                }
                path.close();
            }
        }
        // An empty layer has no path.
        if let Some(path) = path.finish() {
            out.fill_path(&path, &Self::paint(), FillRule::EvenOdd, self.to, None);
        }
        Ok(out)
    }

    #[expect(clippy::cast_possible_truncation, reason = "pixels")]
    fn holes(&self, look: &Look) -> Result<Pixmap, Error> {
        let mut out = self.blank()?;
        for Drill { path: way, d } in &look.holes {
            let mut path = PathBuilder::new();
            path.move_to(way.start.x as f32, way.start.y as f32);
            // A line without a length would not be drawn.
            path.line_to(way.end.x as f32 + 1e-4, way.end.y as f32);
            let stroke = Stroke {
                width: *d as f32,
                line_cap: LineCap::Round,
                ..Stroke::default()
            };
            let path = path.finish().ok_or("a hole without a place")?;
            out.stroke_path(&path, &Self::paint(), &stroke, self.to, None);
        }
        Ok(out)
    }
}

fn side(sheet: &Sheet, face: &Face, board: &Pixmap, holes: &Pixmap) -> Result<RgbaImage, Error> {
    let layer = |shapes: &MultiPolygon| sheet.fill(&shapes.0);
    let (copper, open) = (layer(&face.copper)?, layer(&face.mask)?);
    let white = layer(&face.silkscreen)?;
    let (w, h) = (sheet.width, sheet.height);
    let mut out = RgbaImage::new(w, h);
    for (x, y, pixel) in out.enumerate_pixels_mut() {
        let on = |p: &Pixmap| p.pixel(x, y).is_some_and(|p| p.alpha() > 0);
        let [r, g, b] = match (on(&open), on(&copper)) {
            (true, true) => TIN,
            (true, false) => BARE,
            (false, _) if on(&white) => WHITE,
            (false, true) => COVERED,
            (false, false) => MASK,
        };
        let solid = on(board) && !on(holes);
        pixel.0 = [r, g, b, if solid { 255 } else { 0 }];
    }
    Ok(resize(&out, w / FINE, h / FINE, FilterType::Lanczos3))
}

fn png(picture: &RgbaImage) -> Result<Vec<u8>, Error> {
    let mut out = std::io::Cursor::new(vec![]);
    picture.write_to(&mut out, ImageFormat::Png)?;
    Ok(out.into_inner())
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "at most 8000 pixels"
)]
pub fn draw(name: Name) -> Result<Print, Error> {
    let archive = std::fs::read(pcb().join(format!("gerber/desk-{name}.zip")))?;
    let look = Look::read(name, &archive)?;
    let bounds = look
        .outline
        .bounding_rect()
        .ok_or("a board without a size")?;
    let (w, h) = (bounds.width(), bounds.height());
    let scale = f64::min(30.0, 4000.0 / w.max(h)) * f64::from(FINE);
    let sheet = Sheet {
        width: (w * scale).round() as u32,
        height: (h * scale).round() as u32,
        // y goes down in the picture.
        to: Transform::from_row(
            scale as f32,
            0.0,
            0.0,
            -scale as f32,
            (-bounds.min().x * scale) as f32,
            (bounds.max().y * scale) as f32,
        ),
    };
    let board = sheet.fill(std::slice::from_ref(&look.outline))?;
    let holes = sheet.holes(&look)?;
    let mut area = look.outline.unsigned_area();
    let mut small = vec![];
    for Drill { path: way, d } in &look.holes {
        let length = Euclidean.length(way);
        area -= std::f64::consts::PI * d * d / 4.0 + length * d;
        if *d < 0.5 && length == 0.0 {
            small.push([way.start.x, way.start.y, *d]);
        }
    }
    let top = side(&sheet, &look.top, &board, &holes)?;
    let bottom = flip_horizontal(&side(&sheet, &look.bottom, &board, &holes)?);
    Ok(Print {
        top: png(&top)?,
        bottom: png(&bottom)?,
        area,
        small,
    })
}
