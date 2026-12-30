//! The picture on the screen of the desk, 480 by 320 as the panel has it: written as SVG, drawn by resvg.

use std::fmt::Write as _;
use std::sync::{Arc, LazyLock};

use cab_bridge_brand::DARK;
use cab_bridge_ui::fonts::{PLEX_MONO, PLEX_SANS};
use cab_bridge_ui::rgb;
use egui::Color32;
use resvg::{tiny_skia, usvg};

use crate::controller::{VehicleMode, VehiclePage, VehicleRow};
use crate::i18n::{Language, tr};
use crate::live::View;
use crate::twin;

pub const SIZE: [usize; 2] = [480, 320];
const SANS: &str = "IBM Plex Sans";
const MONO: &str = "IBM Plex Mono";
/// The screen has the dark colours of the brand.
const INK: Color32 = rgb(DARK.ink);
const DIM: Color32 = rgb(DARK.dim);
const LIVE: Color32 = rgb(DARK.live);
const PAGE: Color32 = rgb(DARK.page);
const CARD: Color32 = rgb(DARK.card);
const CHOSEN: Color32 = rgb(DARK.chosen);
/// The list of the vehicle page stands between these lines.
const TOP: f32 = 57.0;
const FOOT: f32 = 280.0;
/// Between two cards of the list.
const GAP: f32 = 6.0;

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
            resvg::render(
                &tree,
                resvg::tiny_skia::Transform::default(),
                &mut pixels.as_mut(),
            );
        }
        egui::ColorImage::from_rgba_premultiplied(SIZE, pixels.data())
    }
}

/// The picture inside a page, painted again only when it changes.
#[derive(Default)]
pub struct Monitor(Option<Painted>);

struct Painted {
    lcd: Lcd,
    texture: egui::TextureHandle,
}

impl Monitor {
    /// As wide as `width`, three to two.
    pub fn show(&mut self, ui: &mut egui::Ui, lcd: Lcd, width: f32) -> egui::Response {
        let same = self.0.take().filter(|shown| shown.lcd == lcd);
        let Painted { lcd, texture } = self.0.insert(same.unwrap_or_else(|| {
            let linear = egui::TextureOptions::LINEAR;
            let texture = ui.ctx().load_texture("lcd", lcd.paint(), linear);
            Painted { lcd, texture }
        }));
        let size = egui::vec2(width, width / 1.5);
        let picture = egui::Image::new((texture.id(), size))
            .corner_radius(cab_bridge_ui::FRAME)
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

/// A rectangle of the picture, from its top left corner.
#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

const fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
    Area { x, y, w, h }
}

/// Where a text stands and how wide it may be.
#[derive(Clone, Copy)]
struct Line {
    x: f32,
    y: f32,
    max: f32,
}

const fn line(x: f32, y: f32, max: f32) -> Line {
    Line { x, y, max }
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

    /// Text around its middle line.
    fn label(&mut self, text: &str, middle: Line, font: Font) {
        let y = middle.y + font.size * 0.35;
        self.text(text, Line { y, ..middle }, font);
    }

    fn rect(&mut self, area: Area, radius: f32, color: Color32) {
        let Area { x, y, w, h } = area;
        // An empty bar: usvg warns about it with every picture.
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let color = hex(color);
        if write!(
            self.0,
            r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{radius}" fill="{color}"/>"#
        )
        .is_err()
        {
            // Writing into a String does not fail.
        }
    }

    /// Text on its baseline, squeezed into `max` like the canvas of the old app did.
    fn text(&mut self, text: &str, line: Line, font: Font) {
        let Line { x, y, max } = line;
        let anchor = font.anchor.svg();
        let wide = width(&element(text, font, ""));
        let squeeze = if wide > max { max / wide } else { 1.0 };
        let place =
            format!(r#"transform="translate({x} {y}) scale({squeeze} 1)" text-anchor="{anchor}""#);
        self.0.push_str(&element(text, font, &place));
    }
}

/// A text as SVG, with the attributes of its place.
fn element(text: &str, font: Font, place: &str) -> String {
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
        ..
    } = font;
    let color = hex(color);
    // Plex Mono has one weight: a thin outline thickens it.
    let bold = if family == MONO && weight > 400 {
        format!(r#" stroke="{color}" stroke-width="{}""#, size / 28.0)
    } else {
        String::new()
    };
    format!(
        r#"<text {place} font-family="{family}" font-size="{size}" font-weight="{weight}" fill="{color}"{bold}>{text}</text>"#
    )
}

/// The text in one line or two. What is still too long ends with dots.
fn wrapped(text: &str, font: Font, max: f32) -> Vec<String> {
    let fits = |text: &str| width(&element(text, font, "")) <= max;
    if fits(text) {
        return vec![text.to_owned()];
    }
    let words: Vec<_> = text.split_whitespace().collect();
    let first = (1..words.len())
        .rev()
        .find_map(|n| words.get(..n).map(|w| w.join(" ")).filter(|w| fits(w)));
    let (mut lines, mut rest) = match first {
        Some(first) => {
            let count = first.split_whitespace().count();
            (
                vec![first],
                words.into_iter().skip(count).collect::<Vec<_>>().join(" "),
            )
        }
        None => (Vec::new(), text.to_owned()),
    };
    if !fits(&rest) {
        while !rest.is_empty() && !fits(&format!("{rest}…")) {
            rest.pop();
        }
        rest = format!("{}…", rest.trim_end());
    }
    lines.push(rest);
    lines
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
    c.rect(area(0.0, 0.0, 480.0, 320.0), 0.0, PAGE);
    c.rect(area(0.0, 0.0, 480.0, 27.0), 0.0, CARD);
    let head = mono(19.0, 700, Color32::WHITE, Anchor::Start);
    c.text(title, line(9.0, 20.0, 440.0), head);
    for (i, g) in d.gauges.iter().enumerate() {
        let y = 68.0 + 50.0 * i as f32;
        let name = mono(20.0, 400, Color32::WHITE, Anchor::Start);
        c.text(&g.name, line(10.0, y, 222.0), name);
        let value = match language {
            Language::Polish => g.value.replacen('.', ",", 1),
            Language::English => g.value.clone(),
        };
        let big = mono(32.0, 700, Color32::WHITE, Anchor::End);
        c.text(&value, line(470.0, y, 224.0), big);
        c.rect(area(10.0, y + 8.0, 460.0, 5.0), 0.0, rgb(DARK.track));
        c.rect(area(10.0, y + 8.0, 460.0 * g.part, 5.0), 0.0, g.color);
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
            area(x, y, 235.0, height),
            0.0,
            if l.on { l.color } else { CARD },
        );
        let ink = if l.on { PAGE } else { DIM };
        let font = mono(size, 700, ink, Anchor::Middle);
        c.text(&l.name, line(x + 117.0, y + base, 218.0), font);
    }
    c.end()
}

fn sans(size: f32, color: Color32, anchor: Anchor) -> Font {
    Font {
        family: SANS,
        size,
        weight: 500,
        color,
        anchor,
    }
}

fn vehicle(title: &str, page: &VehiclePage) -> Svg {
    let mut c = Svg::new();
    c.rect(area(0.0, 0.0, 480.0, 320.0), 0.0, PAGE);
    let selected = usize::try_from(page.selected).ok();
    let current = selected.and_then(|i| page.rows.get(i));
    match current.filter(|_| page.mode != VehicleMode::List) {
        Some(row) => chosen_row(&mut c, page.mode, row),
        None => rows(&mut c, &page.rows, selected),
    }
    // The list runs under both.
    c.rect(area(0.0, 0.0, 480.0, TOP), 0.0, PAGE);
    let head = sans(26.0, INK, Anchor::Start);
    c.label(title, line(20.0, 28.0, 315.0), head);
    for i in 0..5 {
        let color = if i == 0 { LIVE } else { rgb(DARK.edge) };
        c.rect(area(355.0 + i as f32 * 22.0, 26.0, 16.0, 5.0), 2.0, color);
    }
    c.rect(area(0.0, FOOT, 480.0, 320.0 - FOOT), 0.0, CARD);
    let footer = tr("MENU · vehicle controls");
    let font = sans(16.0, DIM, Anchor::Start);
    c.label(footer, line(18.0, 301.0, 446.0), font);
    c.end()
}

/// One function of the vehicle: its value being chosen, or the command being confirmed.
fn chosen_row(c: &mut Svg, mode: VehicleMode, row: &VehicleRow) {
    let VehicleRow { name, value } = row;
    let head = if mode == VehicleMode::Confirm {
        tr("Confirm command")
    } else {
        tr("Choose value")
    };
    let font = sans(19.0, rgb(DARK.warning), Anchor::Start);
    c.label(head, line(22.0, 91.0, 430.0), font);
    let lines = wrapped(name, sans(30.0, INK, Anchor::Start), 436.0);
    match lines.as_slice() {
        [one] => c.label(
            one,
            line(22.0, 130.0, 436.0),
            sans(30.0, INK, Anchor::Start),
        ),
        _ => {
            for (i, words) in wrapped(name, sans(22.0, INK, Anchor::Start), 436.0)
                .iter()
                .enumerate()
            {
                let at = line(22.0, 119.0 + i as f32 * 27.0, 436.0);
                c.label(words, at, sans(22.0, INK, Anchor::Start));
            }
        }
    }
    if mode == VehicleMode::Choose {
        c.rect(area(18.0, 167.0, 444.0, 92.0), 14.0, CHOSEN);
        let value = if value == "?" { "…" } else { value };
        let font = sans(45.0, INK, Anchor::Middle);
        c.label(value, line(240.0, 213.0, 420.0), font);
    } else {
        let ask = tr("Send command to SimRail?");
        let font = sans(24.0, INK, Anchor::Start);
        c.label(ask, line(20.0, 198.0, 440.0), font);
        let hold = tr("Hold MENU to cancel");
        let font = sans(18.0, DIM, Anchor::Start);
        c.label(hold, line(20.0, 238.0, 440.0), font);
    }
}

/// A function in the list, as high as its name needs.
struct Card<'a> {
    row: &'a VehicleRow,
    name: Vec<String>,
}

impl Card<'_> {
    fn height(&self) -> f32 {
        22.0 + 25.0 * self.name.len() as f32
    }
}

/// How far the list is scrolled: the chosen card stands in the middle, as far as the ends of the list allow.
fn scrolled(heights: &[f32], selected: Option<usize>, room: f32) -> f32 {
    let before = |n: usize| heights.iter().take(n).map(|h| h + GAP).sum::<f32>();
    let Some((at, height)) = selected.and_then(|i| Some((i, heights.get(i)?))) else {
        return 0.0;
    };
    let most = (before(heights.len()) - GAP - room).max(0.0);
    (before(at) + height / 2.0 - room / 2.0).clamp(0.0, most)
}

fn rows(c: &mut Svg, rows: &[VehicleRow], selected: Option<usize>) {
    let font = sans(21.0, INK, Anchor::Start);
    let cards: Vec<_> = rows
        .iter()
        .map(|row| Card {
            row,
            name: wrapped(&row.name, font, 290.0),
        })
        .collect();
    let heights: Vec<_> = cards.iter().map(Card::height).collect();
    let mut y = TOP - scrolled(&heights, selected, FOOT - TOP - GAP);
    for (i, card) in cards.iter().enumerate() {
        let height = card.height();
        if selected == Some(i) {
            c.rect(area(12.0, y, 456.0, height), 9.0, LIVE);
            let inside = area(14.0, y + 2.0, 452.0, height - 4.0);
            c.rect(inside, 7.0, CHOSEN);
        } else {
            c.rect(area(12.0, y, 456.0, height), 9.0, CARD);
        }
        for (n, words) in card.name.iter().enumerate() {
            let middle = y + 23.5 + n as f32 * 25.0;
            c.label(words, line(28.0, middle, 290.0), font);
        }
        let (value, color) = match card.row.value.as_str() {
            "?" => ("—", DIM),
            "" => (tr("Pulse"), DIM),
            v => (v, LIVE),
        };
        let font = sans(18.0, color, Anchor::End);
        c.label(value, line(452.0, y + height / 2.0, 124.0), font);
        y += height + GAP;
    }
    if rows.is_empty() {
        let none = tr("No functions to display");
        let font = sans(24.0, DIM, Anchor::Start);
        c.label(none, line(22.0, 107.0, 425.0), font);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same vehicle with the pressures of a drive.
    fn on_the_way(v: &View) -> View {
        let mut driving = v.clone();
        driving.game = true;
        driving.simulator.timestamp = 1;
        for (name, value) in [
            ("pipe_pressure", 5.0),
            ("brakecyl_pressure", 0.0),
            ("supply_pressure", 8.4),
        ] {
            let topic = format!("physics_output_impuls/{name}");
            driving.simulator.gauges.insert(topic, value);
        }
        driving
    }

    /// Every face with text and lamps, also for a look at it: `PICTURES=folder`.
    #[test]
    fn every_face_is_painted_and_a_long_value_is_squeezed() {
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
        let long = [
            ("Pantograph front", "On"),
            ("Cab activation", "On"),
            ("Signal lights", "Low"),
            ("Reset converter", ""),
            ("Cruise control", "?"),
        ];
        let scrolled = |selected| {
            let mut page = page(VehicleMode::List, &long);
            page.selected = selected;
            Lcd::vehicle(page)
        };
        let v = View {
            profile: serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).ok(),
            ..View::default()
        };
        let faces = [
            ("waiting", Lcd::driving(&v)),
            ("driving", Lcd::driving(&on_the_way(&v))),
            ("list", Lcd::vehicle(page(VehicleMode::List, &rows))),
            ("choose", Lcd::vehicle(page(VehicleMode::Choose, &rows))),
            ("confirm", Lcd::vehicle(page(VehicleMode::Confirm, &rows))),
            ("first", scrolled(0)),
            ("middle", scrolled(2)),
            ("last", scrolled(4)),
            ("empty", Lcd::vehicle(page(VehicleMode::List, &[]))),
        ];
        for (name, lcd) in faces {
            let picture = lcd.paint();
            let bright = picture.pixels().iter().filter(|p| p.g() > 0x80).count();
            assert!(bright > 200, "no text on {name}");
            if let Some(folder) = std::env::var_os("PICTURES") {
                let bytes = picture
                    .pixels()
                    .iter()
                    .flat_map(egui::Color32::to_array)
                    .collect();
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
        let narrow = line(0.0, 20.0, 100.0);
        c.text("WWWWWWWWWWWWWWWWWWWWWWWW", narrow, font);
        assert!(c.0.contains("scale(0."), "{}", c.0);
    }

    #[test]
    fn a_long_name_takes_two_lines_and_is_never_squeezed() {
        let font = sans(21.0, INK, Anchor::Start);
        let lines = |text| wrapped(text, font, 290.0);
        assert_eq!(lines("Cab activation"), ["Cab activation"]);
        let two = lines("Battery with a very long name of its own");
        assert_eq!(two.len(), 2);
        assert_eq!(two.join(" "), "Battery with a very long name of its own");
        let cut = lines("Battery with a very long name that does not fit into two lines either");
        assert_eq!(cut.len(), 2);
        assert!(
            cut.iter().all(|l| width(&element(l, font, "")) <= 290.0),
            "{cut:?}"
        );
        assert!(cut.last().unwrap().ends_with('…'), "{cut:?}");
        assert_eq!(lines(&"W".repeat(60)).len(), 1);
    }

    #[test]
    fn the_list_scrolls_with_the_chosen_card() {
        let heights = [47.0; 5];
        let at = |selected| scrolled(&heights, selected, 200.0);
        assert_eq!(at(None), 0.0);
        assert_eq!(at(Some(0)), 0.0);
        assert!(at(Some(2)) > 0.0 && at(Some(2)) < at(Some(4)));
        // The end of the last card is the end of the list.
        assert_eq!(at(Some(4)), 5.0 * 47.0 + 4.0 * GAP - 200.0);
        assert_eq!(scrolled(&[47.0; 2], Some(1), 200.0), 0.0);
    }
}
