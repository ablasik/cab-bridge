//! The picture on the screen of the desk, 480 by 320 as the panel has it: written as SVG, drawn by resvg.

use std::fmt::Write as _;
use std::sync::{Arc, LazyLock};

use dragon_bridge_ui::fonts::{PLEX_MONO, PLEX_SANS};
use dragon_bridge_ui::rgb;
use egui::Color32;
use resvg::{tiny_skia, usvg};

use crate::controller::{VehicleMode, VehiclePage, VehicleRow};
use crate::i18n::{Language, tr};
use crate::live::View;
use crate::twin;

pub const SIZE: [usize; 2] = [480, 320];
const SANS: &str = "IBM Plex Sans";
const MONO: &str = "IBM Plex Mono";
const INK: Color32 = rgb(0xf1f6fc);
const DIM: Color32 = rgb(0xb1c6d9);
const CYAN: Color32 = rgb(0x5de4e5);

/// Everything the picture shows. Equal contents give equal pictures.
#[derive(Clone, Debug, PartialEq)]
pub struct Lcd {
    pub language: Language,
    pub title: String,
    pub face: Face,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    Driving(twin::Dashboard),
    Vehicle(VehiclePage),
}

impl Lcd {
    pub fn driving(v: &View) -> Self {
        let title = if v.port.as_deref() == Some("demo") {
            tr("Local demo")
        } else if v.game && v.simulator.timestamp > 0 {
            tr("Driving")
        } else {
            tr("Waiting for telemetry")
        };
        Self::new(title, Face::Driving(twin::dashboard_of(v)))
    }

    pub fn vehicle(page: VehiclePage) -> Self {
        Self::new(tr("Vehicle"), Face::Vehicle(page))
    }

    fn new(title: &str, face: Face) -> Self {
        Self {
            language: crate::i18n::language(),
            title: title.into(),
            face,
        }
    }

    pub fn paint(&self) -> egui::ColorImage {
        let svg = match &self.face {
            Face::Driving(d) => driving(&self.title, d, self.language),
            Face::Vehicle(page) => vehicle(&self.title, page),
        };
        #[expect(clippy::cast_possible_truncation, reason = "a small constant")]
        let [w, h] = SIZE.map(|s| s as u32);
        let Some(mut pixels) = tiny_skia::Pixmap::new(w, h) else {
            return egui::ColorImage::filled(SIZE, Color32::BLACK);
        };
        if let Ok(tree) = usvg::Tree::from_str(&svg.0, &OPTIONS) {
            resvg::render(&tree, Default::default(), &mut pixels.as_mut());
        }
        egui::ColorImage::from_rgba_premultiplied(SIZE, pixels.data())
    }
}

/// The picture inside a page, painted again only when it changes.
#[derive(Default)]
pub struct Monitor(Option<(Lcd, egui::TextureHandle)>);

impl Monitor {
    /// As wide as `width`, three to two.
    pub fn show(&mut self, ui: &mut egui::Ui, lcd: Lcd, width: f32) -> egui::Response {
        let same = self.0.take().filter(|(shown, _)| *shown == lcd);
        let (lcd, texture) = self.0.insert(same.unwrap_or_else(|| {
            let linear = egui::TextureOptions::LINEAR;
            let texture = ui.ctx().load_texture("lcd", lcd.paint(), linear);
            (lcd, texture)
        }));
        let size = egui::vec2(width, width / 1.5);
        let picture = egui::Image::new((texture.id(), size))
            .corner_radius(8)
            .sense(egui::Sense::hover());
        let response = ui.add(picture);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &lcd.title));
        response
    }
}

static OPTIONS: LazyLock<usvg::Options<'static>> = LazyLock::new(|| {
    let mut fonts = usvg::fontdb::Database::new();
    fonts.load_font_data(PLEX_SANS.to_vec());
    fonts.load_font_data(PLEX_MONO.to_vec());
    usvg::Options {
        fontdb: Arc::new(fonts),
        ..Default::default()
    }
});

/// Where a text stands on its point.
#[derive(Clone, Copy)]
enum Anchor {
    Start,
    Middle,
    End,
}

impl Anchor {
    fn svg(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Middle => "middle",
            Self::End => "end",
        }
    }
}

#[derive(Clone, Copy)]
struct Font {
    family: &'static str,
    size: f32,
    weight: u16,
    color: Color32,
    anchor: Anchor,
}

/// As SVG writes a colour.
fn hex(color: Color32) -> String {
    let [r, g, b, _] = color.to_array();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The document being written.
struct Svg(String);

impl Svg {
    fn new() -> Self {
        let [w, h] = SIZE;
        Self(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">"#
        ))
    }

    fn end(mut self) -> Self {
        self.0.push_str("</svg>");
        self
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color32) {
        // An empty bar: usvg warns about it with every picture.
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let color = hex(color);
        let _ = write!(
            self.0,
            r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{radius}" fill="{color}"/>"##
        );
    }

    /// Text on its baseline, squeezed into `max` like the canvas of the old app did.
    fn text(&mut self, text: &str, x: f32, y: f32, max: f32, font: Font) {
        let text: String = text
            .chars()
            .filter(|c| !c.is_control())
            .map(|c| match c {
                '&' => "&amp;".into(),
                '<' => "&lt;".into(),
                '>' => "&gt;".into(),
                c => c.to_string(),
            })
            .collect();
        let Font {
            family,
            size,
            weight,
            color,
            anchor,
        } = font;
        let (anchor, color) = (anchor.svg(), hex(color));
        // Plex Mono has one weight: a thin outline thickens it.
        let bold = if family == MONO && weight > 400 {
            format!(r##" stroke="{color}" stroke-width="{}""##, size / 28.0)
        } else {
            String::new()
        };
        let element = |place: String| {
            format!(
                r##"<text {place} font-family="{family}" font-size="{size}" font-weight="{weight}" fill="{color}"{bold}>{text}</text>"##
            )
        };
        let wide = width(&element(String::new()));
        let squeeze = if wide > max { max / wide } else { 1.0 };
        self.0.push_str(&element(format!(
            r#"transform="translate({x} {y}) scale({squeeze} 1)" text-anchor="{anchor}""#
        )));
    }
}

/// How wide a text comes out.
fn width(element: &str) -> f32 {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="100">{element}</svg>"#
    );
    let tree = usvg::Tree::from_str(&svg, &OPTIONS).ok();
    tree.and_then(|t| t.root().abs_bounding_box())
        .map_or(0.0, |bounds| bounds.width())
}

fn driving(title: &str, d: &twin::Dashboard, language: Language) -> Svg {
    let mono = |size, weight, color, anchor| Font {
        family: MONO,
        size,
        weight,
        color,
        anchor,
    };
    let mut c = Svg::new();
    c.rect(0.0, 0.0, 480.0, 320.0, 0.0, rgb(0x030608));
    c.rect(0.0, 0.0, 480.0, 27.0, 0.0, rgb(0x24446d));
    c.text(
        title,
        9.0,
        20.0,
        440.0,
        mono(19.0, 700, Color32::WHITE, Anchor::Start),
    );
    for (i, g) in d.gauges.iter().enumerate() {
        let y = 68.0 + 50.0 * i as f32;
        let name = mono(20.0, 400, Color32::WHITE, Anchor::Start);
        c.text(&g.name, 10.0, y, 222.0, name);
        let value = match language {
            Language::Polish => g.value.replacen('.', ",", 1),
            Language::English => g.value.clone(),
        };
        c.text(
            &value,
            470.0,
            y,
            224.0,
            mono(32.0, 700, Color32::WHITE, Anchor::End),
        );
        c.rect(10.0, y + 8.0, 460.0, 5.0, 0.0, rgb(0x242e3a));
        c.rect(10.0, y + 8.0, 460.0 * g.part, 5.0, 0.0, g.color);
    }
    for (i, l) in d.lamps.iter().enumerate() {
        let x = 3.0 + (i % 2) as f32 * 239.0;
        let row = i / 2;
        let y = 188.0
            + if row > 0 {
                14.0 + row as f32 * 28.0
            } else {
                0.0
            };
        let (height, size, base) = if row > 0 {
            (26.0, 18.0, 20.0)
        } else {
            (38.0, 23.0, 27.0)
        };
        c.rect(
            x,
            y,
            235.0,
            height,
            0.0,
            if l.on { l.color } else { rgb(0x242b38) },
        );
        let ink = if l.on { rgb(0x05080b) } else { rgb(0x95a2b3) };
        let font = mono(size, 700, ink, Anchor::Middle);
        c.text(&l.name, x + 117.0, y + base, 218.0, font);
    }
    c.end()
}

fn vehicle(title: &str, page: &VehiclePage) -> Svg {
    let mut c = Svg::new();
    // Text around its middle line.
    let label = |c: &mut Svg, text: &str, x, y: f32, max, size: f32, color, anchor| {
        let font = Font {
            family: SANS,
            size,
            weight: 500,
            color,
            anchor,
        };
        c.text(text, x, y + size * 0.35, max, font);
    };
    c.rect(0.0, 0.0, 480.0, 320.0, 0.0, rgb(0x0b1421));
    c.rect(0.0, 0.0, 480.0, 57.0, 0.0, rgb(0x142436));
    label(&mut c, title, 20.0, 28.0, 315.0, 26.0, INK, Anchor::Start);
    for i in 0..5 {
        let color = if i == 0 { CYAN } else { rgb(0x526578) };
        c.rect(355.0 + i as f32 * 22.0, 26.0, 16.0, 5.0, 2.0, color);
    }
    let selected = usize::try_from(page.selected).ok();
    let current = selected.and_then(|i| page.rows.get(i));
    if let Some(VehicleRow { name, value }) = current.filter(|_| page.mode != VehicleMode::List) {
        let head = if page.mode == VehicleMode::Confirm {
            tr("Confirm command")
        } else {
            tr("Choose value")
        };
        label(
            &mut c,
            head,
            22.0,
            91.0,
            430.0,
            19.0,
            rgb(0xffc56b),
            Anchor::Start,
        );
        label(&mut c, name, 22.0, 132.0, 425.0, 30.0, INK, Anchor::Start);
        if page.mode == VehicleMode::Choose {
            c.rect(18.0, 167.0, 444.0, 92.0, 14.0, rgb(0x12435b));
            let value = if value == "?" { "…" } else { value };
            label(
                &mut c,
                value,
                240.0,
                213.0,
                420.0,
                45.0,
                INK,
                Anchor::Middle,
            );
        } else {
            let ask = tr("Send command to SimRail?");
            label(&mut c, ask, 20.0, 198.0, 440.0, 24.0, INK, Anchor::Start);
            let hold = tr("Hold MENU to cancel");
            label(&mut c, hold, 20.0, 238.0, 440.0, 18.0, DIM, Anchor::Start);
        }
    } else {
        for (i, VehicleRow { name, value }) in page.rows.iter().enumerate() {
            let y = 86.0 + i as f32 * 43.0;
            let chosen = selected == Some(i);
            if chosen {
                c.rect(9.0, y - 20.0, 456.0, 40.0, 9.0, rgb(0x12435b));
                c.rect(10.0, y - 11.0, 4.0, 22.0, 2.0, CYAN);
            } else if i > 0 && selected != Some(i - 1) {
                c.rect(60.0, y - 22.0, 400.0, 1.0, 0.0, rgb(0x26394c));
            }
            let mark = if chosen { "›" } else { "·" };
            label(&mut c, mark, 30.0, y - 1.0, 24.0, 28.0, CYAN, Anchor::Start);
            label(&mut c, name, 61.0, y, 248.0, 21.0, INK, Anchor::Start);
            let (value, color) = match value.as_str() {
                "?" => ("—", DIM),
                "" => (tr("Pulse"), CYAN),
                v => (v, CYAN),
            };
            label(&mut c, value, 431.0, y, 118.0, 18.0, color, Anchor::End);
        }
        if page.rows.is_empty() {
            let none = tr("No functions to display");
            label(&mut c, none, 22.0, 107.0, 425.0, 24.0, DIM, Anchor::Start);
        }
    }
    c.rect(0.0, 280.0, 480.0, 40.0, 0.0, rgb(0x142436));
    let footer = tr("MENU · vehicle controls");
    label(&mut c, footer, 18.0, 301.0, 446.0, 16.0, DIM, Anchor::Start);
    c.end()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every face with text and lamps, also for a look at it: `PICTURES=folder`.
    #[test]
    fn every_face_is_painted_and_a_long_name_is_squeezed() {
        let page = |mode, rows: &[(&str, &str)]| VehiclePage {
            selected: 0,
            mode,
            rows: rows
                .iter()
                .map(|(name, value)| VehicleRow {
                    name: name.to_string(),
                    value: value.to_string(),
                })
                .collect(),
        };
        let rows = [
            ("Battery <&> with a very long name that does not fit", ""),
            ("Cab", "?"),
        ];
        let mut v = View::default();
        v.profile = serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).ok();
        let faces = [
            ("driving", Lcd::driving(&v)),
            ("list", Lcd::vehicle(page(VehicleMode::List, &rows))),
            ("choose", Lcd::vehicle(page(VehicleMode::Choose, &rows))),
            ("confirm", Lcd::vehicle(page(VehicleMode::Confirm, &rows))),
            ("empty", Lcd::vehicle(page(VehicleMode::List, &[]))),
        ];
        for (name, lcd) in faces {
            let picture = lcd.paint();
            let bright = picture.pixels().iter().filter(|p| p.g() > 0x80).count();
            assert!(bright > 200, "no text on {name}");
            if let Some(folder) = std::env::var_os("PICTURES") {
                let bytes = picture.pixels().iter().flat_map(|p| p.to_array()).collect();
                let file = std::path::Path::new(&folder).join(format!("lcd-{name}.png"));
                image::RgbaImage::from_raw(480, 320, bytes)
                    .unwrap()
                    .save(file)
                    .unwrap();
            }
        }
        let font = Font {
            family: SANS,
            size: 20.0,
            weight: 500,
            color: INK,
            anchor: Anchor::Start,
        };
        let mut c = Svg::new();
        c.text("WWWWWWWWWWWWWWWWWWWWWWWW", 0.0, 20.0, 100.0, font);
        assert!(c.0.contains("scale(0."), "{}", c.0);
    }
}
