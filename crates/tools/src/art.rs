//! Artwork of the firmware in crates/firmware: `src/assets.rs` with its data for the screen, and `page.css` for the settings
//! page.

use std::fmt::Write as _;
use std::path::PathBuf;

use image::imageops::{FilterType, resize};
use image::{GrayImage, Luma};
use resvg::tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};
use resvg::usvg;
use schemars::JsonSchema;
use serde::Deserialize;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, HintingInstance, HintingOptions, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

use cab_bridge_brand::{DARK, LIGHT, Named, Palette};

use crate::cad::{Inputs, Taken};
use crate::{Done, Error, root};

/// crates/firmware/art/art.json
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Art {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    sizes: Vec<Letters>,
    /// Behind ASCII, in the order of `POLISH_LETTERS`.
    letters: String,
    pictures: Vec<Picture>,
    page: Page,
    icons: Vec<Icon>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Letters {
    pixels: u16,
    weight: f32,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Picture {
    name: String,
    file: String,
    /// Stands for ANGLE in the drawing.
    angle: Option<i32>,
    size: [u32; 2],
}

/// Of the settings page.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Page {
    /// The part of IBM Plex Sans that the page needs, made with hb-subset, see docs/7-software.mdx.
    font: String,
    night: String,
    lever: String,
}

/// A path on a grid of 24 units, in all its sizes.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Icon {
    name: String,
    pixels: Vec<u32>,
    path: String,
}

struct Atlas {
    /// Four bits for each pixel, two in a byte.
    coverage: Vec<u8>,
    text: String,
    pictures: Vec<File>,
}

/// In the folder with the data of the firmware.
struct File {
    name: String,
    content: Vec<u8>,
}

/// Where a picture sits from the pen, and how far the pen moves.
#[derive(Default)]
struct Place {
    x: i32,
    y: i32,
    advance: i32,
}

impl Atlas {
    fn mask(&mut self, picture: &GrayImage, at: &Place) -> String {
        let offset = self.coverage.len();
        for pair in picture.as_raw().chunks(2) {
            if let [high, rest @ ..] = pair {
                let low = rest.first().copied().unwrap_or(0);
                self.coverage.push((high & 0xf0) | (low >> 4));
            }
        }
        let (w, h) = picture.dimensions();
        let Place { x, y, advance } = at;
        format!("Mask {{ offset: {offset}, w: {w}, h: {h}, x: {x}, y: {y}, advance: {advance} }}")
    }
}

/// The outline of a letter, y down.
#[derive(Default)]
struct Pen(PathBuilder);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, -y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, -y);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(a, -b, x, -y);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(a, -b, c, -d, x, -y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

fn alpha(picture: &Pixmap) -> GrayImage {
    GrayImage::from_fn(picture.width(), picture.height(), |x, y| {
        Luma([picture
            .pixel(x, y)
            .map_or(0, resvg::tiny_skia::PremultipliedColorU8::alpha)])
    })
}

struct Letter {
    picture: GrayImage,
    place: Place,
}

/// A letter on whole pixels, as the hints of the font place it.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "letters of at most 48 pixels"
)]
fn letter(
    font: &FontRef,
    hints: &HintingInstance,
    size: u16,
    weight: LocationRef,
    letter: char,
) -> Result<Letter, Error> {
    let glyph = font.charmap().map(letter);
    let glyph = glyph.ok_or_else(|| format!("no letter {letter:?} in the font"))?;
    let outline = font.outline_glyphs().get(glyph).ok_or("no outline")?;
    let mut pen = Pen::default();
    let hinted = outline.draw(DrawSettings::hinted(hints, false), &mut pen);
    let hinted = hinted.map_err(|e| format!("{letter:?}: {e}"))?;
    let metrics = font.glyph_metrics(Size::new(f32::from(size)), weight);
    let advance = hinted
        .advance_width
        .or_else(|| metrics.advance_width(glyph));
    let advance = advance.ok_or("no width")?.round() as i32;
    let Some(path) = pen.0.finish() else {
        // A space: as wide as its step, without a picture.
        return Ok(Letter {
            picture: GrayImage::new(advance as u32, 0),
            place: Place {
                advance,
                ..Place::default()
            },
        });
    };
    let bounds = path.bounds();
    let (x, y) = (bounds.left().floor(), bounds.top().floor());
    let (w, h) = (bounds.right().ceil() - x, bounds.bottom().ceil() - y);
    let mut picture = Pixmap::new(w as u32, h as u32).ok_or("an empty letter")?;
    let mut paint = Paint::default();
    paint.set_color(Color::WHITE);
    let to = Transform::from_translate(-x, -y);
    picture.fill_path(&path, &paint, FillRule::Winding, to, None);
    let place = Place {
        x: x as i32,
        y: y as i32,
        advance,
    };
    Ok(Letter {
        picture: alpha(&picture),
        place,
    })
}

fn draw(svg: &str) -> Result<Pixmap, Error> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default())?;
    let size = tree.size().to_int_size();
    let mut picture = Pixmap::new(size.width(), size.height()).ok_or("an empty drawing")?;
    resvg::render(&tree, Transform::default(), &mut picture.as_mut());
    Ok(picture)
}

fn here() -> PathBuf {
    root().join("crates/firmware/art")
}

/// A drawing. {live} and so on stand for the colours of crates/brand.
fn drawing(name: &str, colors: &Palette) -> Result<String, Error> {
    let mut svg = std::fs::read_to_string(here().join(name))?;
    for Named { name, color } in colors.named() {
        svg = svg.replace(&format!("{{{name}}}"), &format!("#{color:06x}"));
    }
    Ok(svg)
}

fn screen(art: &Art) -> Result<Atlas, Error> {
    let mut atlas = Atlas {
        coverage: vec![],
        text: "//! Generated by `cargo tool art`. IBM Plex Sans © IBM Corp., OFL-1.1. See crates/ui/fonts/OFL-Plex-Sans.txt.\n\
               #![expect(clippy::unreadable_literal, reason = \"generated\")]\n\n\
               use crate::drawing::{Font, Mask, Picture};\n\n\
               pub static COVERAGE: &[u8] = include_bytes!(\"../assets/coverage.bin\");\n"
            .into(),
        pictures: vec![],
    };
    // 0x7f is a place holder.
    let letters: Vec<char> = (' '..='~')
        .chain(['?'])
        .chain(art.letters.chars())
        .collect();
    let data = std::fs::read(root().join("crates/ui/fonts/IBMPlexSans-Variable.ttf"))?;
    let font = FontRef::new(&data)?;
    for Letters { pixels, weight } in &art.sizes {
        let size = *pixels;
        let weight = font.axes().location([("wght", *weight)]);
        let hints = HintingInstance::new(
            &font.outline_glyphs(),
            Size::new(f32::from(size)),
            LocationRef::from(&weight),
            HintingOptions::default(),
        )
        .map_err(|e| e.to_string())?;
        let mut table = vec![];
        for c in &letters {
            let Letter { picture, place } =
                letter(&font, &hints, size, LocationRef::from(&weight), *c)?;
            table.push(atlas.mask(&picture, &place));
        }
        let table = table.join(",\n    ");
        writeln!(
            atlas.text,
            "pub static FONT_{size}: Font = Font([\n    {table},\n]);"
        )?;
    }
    for Icon { name, pixels, path } in &art.icons {
        let large = alpha(&draw(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 24 24"><path d="{path}" stroke="white" fill="none" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
        ))?);
        for size in pixels {
            let mask = atlas.mask(
                &resize(&large, *size, *size, FilterType::Lanczos3),
                &Place::default(),
            );
            let name = name.to_uppercase();
            writeln!(atlas.text, "pub const {name}_{size}: Mask = {mask};")?;
        }
    }
    pictures(art, &mut atlas)?;
    Ok(atlas)
}

fn pictures(art: &Art, atlas: &mut Atlas) -> Done {
    for (colors, theme) in [(&DARK, ""), (&LIGHT, "_day")] {
        for Picture {
            name,
            file,
            angle,
            size,
        } in &art.pictures
        {
            let name = format!("{name}{theme}");
            let mut svg = drawing(file, colors)?;
            if let Some(angle) = angle {
                svg = svg.replace("ANGLE", &angle.to_string());
            }
            let picture = draw(&svg)?;
            if [picture.width(), picture.height()] != *size {
                return Err(format!("{name} is not {size:?}").into());
            }
            // The display takes the high byte first.
            let short = |p: &resvg::tiny_skia::PremultipliedColorU8| {
                let five = |v: u8| u16::from(v >> 3);
                let color = five(p.red()) << 11 | u16::from(p.green() >> 2) << 5 | five(p.blue());
                color.to_be_bytes()
            };
            let content = picture.pixels().iter().flat_map(short).collect();
            let [w, h] = size;
            let constant = name.to_uppercase();
            writeln!(
                atlas.text,
                "pub static {constant}: Picture = Picture {{ w: {w}, h: {h}, pixels: include_bytes!(\"../assets/{name}.bin\") }};"
            )?;
            atlas.pictures.push(File {
                name: format!("{name}.bin"),
                content,
            });
        }
    }
    Ok(())
}

#[expect(clippy::indexing_slicing, reason = "six bits for one of 64 letters")]
fn uri(data: &[u8], kind: &str) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = format!("url(data:{kind};base64,");
    for three in data.chunks(3) {
        let byte = |i: usize| u32::from(three.get(i).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for i in 0..4 {
            let six = (bits >> (18 - 6 * i) & 63) as usize;
            out.push(if i <= three.len() {
                LETTERS[six].into()
            } else {
                '='
            });
        }
    }
    out + ")"
}

/// The drawing of the lever in three layers, so that only the handle has to turn.
fn layers(lever: &str) -> Option<[String; 3]> {
    let (opening, rest) = lever.split_once('>')?;
    let (defs, rest) = rest.split_once("</defs>")?;
    let (_background, rest) = rest.split_once("/>")?;
    let (scale, rest) = rest.split_once("<g transform=\"rotate(ANGLE")?;
    // The arm holds no other group.
    let (arm, rest) = rest.split_once("</g>")?;
    let (_turn, handle) = arm.split_once('>')?;
    let (base, _) = rest.rsplit_once("</svg>")?;
    let layer = |shapes: &str| format!("{opening}>{shapes}</svg>");
    Some([
        layer(scale),
        layer(&format!("{defs}</defs><g>{handle}</g>")),
        layer(base),
    ])
}

fn page(page: &Page) -> Result<String, Error> {
    let mut css = String::new();
    writeln!(css, ":root{{{}}}", DARK.css(""))?;
    let font = uri(&std::fs::read(here().join(&page.font))?, "font/ttf");
    writeln!(
        css,
        "@font-face{{font-family:'IBM Plex Sans';src:{font};font-weight:400 700;font-display:swap}}"
    )?;
    // Only a property of the page changes when the lever moves: the three layers stay as they are.
    let night = uri(drawing(&page.night, &DARK)?.as_bytes(), "image/svg+xml");
    writeln!(css, ":root{{--night:{night};")?;
    let layers = layers(&drawing(&page.lever, &DARK)?);
    let layers = layers.ok_or_else(|| format!("{} has other layers", page.lever))?;
    for (name, layer) in ["scale", "handle", "base"].iter().zip(layers) {
        writeln!(css, "--{name}:{};", uri(layer.as_bytes(), "image/svg+xml"))?;
    }
    Ok(css + "}\n")
}

fn read(inputs: &Inputs) -> Result<Art, Error> {
    inputs.read_in(&here(), "art")
}

pub fn run(args: &[String]) -> Done {
    let Taken { inputs, rest } = Inputs::take("art", args)?;
    if !rest.is_empty() {
        return Err("cargo tool art [--input FILE]".into());
    }
    let art = read(&inputs)?;
    let firmware = root().join("crates/firmware");
    let data = firmware.join("assets");
    let (screen, page) = (screen(&art)?, page(&art.page)?);
    std::fs::write(firmware.join("src/assets.rs"), screen.text)?;
    std::fs::write(data.join("coverage.bin"), screen.coverage)?;
    for File { name, content } in screen.pictures {
        std::fs::write(data.join(name), content)?;
    }
    std::fs::write(data.join("page.css"), page)?;
    println!("crates/firmware/src/assets.rs and crates/firmware/assets written");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_page_has_the_drawings_as_they_are() {
        let saved = root().join("crates/firmware/assets/page.css");
        assert!(
            std::fs::read_to_string(saved).unwrap()
                == page(&read(&Inputs::default()).unwrap().page).unwrap(),
            "run cargo tool art"
        );
    }

    #[test]
    fn every_layer_of_the_lever_is_a_drawing() {
        for layer in layers(&drawing("lever.svg", &DARK).unwrap()).unwrap() {
            let picture = draw(&layer).unwrap();
            assert!(picture.pixels().iter().any(|p| p.alpha() > 0));
            assert!(!layer.contains("ANGLE"));
        }
    }
}
