//! Draws the schematics again the way a television set of the fifties had them: one sheet, the signal from left to right, real lines instead of net names.
//!
//! Only the places of the parts stand in `retro_sheets`. Parts, values and connections come from the KiCad projects, which stay the source and are never written.
//! The lines find their way by themselves. A sheet is only written after KiCad reads the same connections from it as from its source.

use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use regex_lite::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::kicad::{self, Node};
use super::retro_sheets::{self, caption};
use crate::{Done, Error};

const U: f64 = 2.54; // one step of the grid in mm, all places are in steps
const PAPER: [(&str, f64, f64); 4] = [
    ("A4", 297.0, 210.0),
    ("A3", 420.0, 297.0),
    ("A2", 594.0, 420.0),
    ("A1", 841.0, 594.0),
];
pub const SMALL: f64 = 1.3; // height of letters in mm
pub const TEXT: f64 = 1.6;
const LINE: f64 = 0.95;
const WIDE: f64 = 0.95; // width of a letter against its height, a little more than KiCad draws
const WAYS: [char; 4] = ['R', 'L', 'D', 'U'];

pub type Cell = (i32, i32);
type Point = (f64, f64);
type Nets = Vec<(String, BTreeSet<(String, String)>)>;
/// Numbers like "1+2", place from the middle of the symbol, direction of the lead.
pub type Pin = (String, i32, i32, char);
/// Place of the reference from the middle and its side: left, right, middle or row. The value stands below it.
pub type Label = (f64, f64, &'static str);

fn step(way: char) -> Cell {
    match way {
        'R' => (1, 0),
        'L' => (-1, 0),
        'D' => (0, 1),
        _ => (0, -1),
    }
}

pub fn pin(numbers: &str, x: i32, y: i32, way: char) -> Pin {
    (numbers.into(), x, y, way)
}

// ---------------------------------------------------------------- KiCad

fn netlist(sheet: &Path) -> Result<Nets, Error> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("n");
    kicad::cli(&[&"sch", &"export", &"netlist", &"-o", &file, &sheet])?;
    let tree = Node::read(&file)?;
    tree.first("nets")?
        .every("net")
        .map(|net| {
            let pins = net
                .every("node")
                .map(|p| Ok((p.first("ref")?.at(1).into(), p.first("pin")?.at(1).into())))
                .collect::<Result<_, Error>>()?;
            Ok((net.first("name")?.at(1).into(), pins))
        })
        .collect()
}

/// 4k7 1% -> 4,7 kΩ 1%
fn value(reference: &str, text: &str) -> String {
    let letters: String = reference
        .chars()
        .take_while(char::is_ascii_uppercase)
        .collect();
    let unit = match letters.replace("RN", "R").as_str() {
        "R" => "Ω",
        "C" => "F",
        "L" => "H",
        _ => return text.into(),
    };
    let form = Regex::new(r"^(\d+x )?(\d+)([pnumkMR]?)(\d*)($|[ A-Z].*)").expect("a fixed pattern");
    let Some(m) = form.captures(text) else {
        return text.into();
    };
    let group = |i| m.get(i).map_or("", |g| g.as_str());
    let spaced = Regex::new(r"(\d)([VAW])").expect("a fixed pattern");
    let rest = spaced.replace_all(group(5), "$1 $2").replace('.', ",");
    let part = match group(4) {
        "" => String::new(),
        part => format!(",{part}"),
    };
    let prefix = group(3).replace('u', "µ");
    format!("{}{}{part} {prefix}{unit}{rest}", group(1), group(2))
}

fn q(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn mm(v: f64) -> String {
    // + 0.0: no -0
    let text = format!("{:.4}", v * U + 0.0);
    text.trim_end_matches('0').trim_end_matches('.').into()
}

/// The same drawing gets the same numbers, so git shows only what changed.
struct Ids<'a>(&'a str, u64);

impl Ids<'_> {
    fn id(&mut self) -> String {
        let hash = Sha256::digest(format!("{} {}", self.0, self.1));
        self.1 += 1;
        let mut b = [0u8; 16];
        b.copy_from_slice(&hash[..16]);
        b[6] = b[6] & 0x0f | 0x40;
        b[8] = b[8] & 0x3f | 0x80;
        let hex = format!("{:032x}", u128::from_be_bytes(b));
        format!(
            "{}-{}-{}-{}-{}",
            &hex[..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..]
        )
    }
}

// ---------------------------------------------------------------- lines

enum Item {
    Line(Vec<Point>, f64, bool, bool),
    Ring(Point, f64, f64, bool, bool),
    Bow([Point; 3], f64),
    Text(Point, String, f64, &'static str, bool, bool),
}

/// Lines of a symbol, or of the sheet. Places from its middle, y down.
#[derive(Default)]
pub struct Pen(Vec<Item>);

impl Pen {
    pub fn styled(&mut self, points: &[Point], width: f64, dash: bool, fill: bool) {
        self.0.push(Item::Line(points.to_vec(), width, dash, fill));
    }

    pub fn line(&mut self, points: &[Point]) {
        self.styled(points, 0.25, false, false);
    }

    pub fn wide(&mut self, points: &[Point], width: f64) {
        self.styled(points, width, false, false);
    }

    pub fn rect(&mut self, [x0, y0, x1, y1]: [f64; 4], width: f64, dash: bool) {
        let points = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
        self.styled(&points, width, dash, false);
    }

    pub fn ring(&mut self, x: f64, y: f64, r: f64) {
        self.0.push(Item::Ring((x, y), r, 0.25, false, false));
    }

    pub fn dot(&mut self, x: f64, y: f64, r: f64) {
        self.0.push(Item::Ring((x, y), r, 0.25, true, false));
    }

    pub fn circle(&mut self, x: f64, y: f64, r: f64, width: f64) {
        self.0.push(Item::Ring((x, y), r, width, false, false));
    }

    pub fn bow(&mut self, points: [Point; 3], width: f64) {
        self.0.push(Item::Bow(points, width));
    }

    /// `to`: left, right or middle. `up` turns the letters.
    pub fn text(&mut self, x: f64, y: f64, text: &str, size: f64, to: &'static str, up: bool) {
        self.0
            .push(Item::Text((x, y), text.into(), size, to, up, false));
    }

    pub fn bold_text(&mut self, x: f64, y: f64, text: &str, size: f64, to: &'static str) {
        self.0
            .push(Item::Text((x, y), text.into(), size, to, false, true));
    }

    /// Solid tip at x, y.
    pub fn arrow(&mut self, x: f64, y: f64, dx: f64, dy: f64, s: f64) {
        let n = dx.hypot(dy);
        let (dx, dy) = (dx / n * s, dy / n * s);
        let points = [
            (x, y),
            (x - dx * 1.5 - dy * 0.6, y - dy * 1.5 + dx * 0.6),
            (x - dx * 1.5 + dy * 0.6, y - dy * 1.5 - dx * 0.6),
            (x, y),
        ];
        self.styled(&points, 0.1, false, true);
    }

    /// From x, y on to the right or down.
    pub fn coil(&mut self, x: f64, y: f64, turns: u32, up: bool) {
        let r = 0.4;
        for i in 0..turns {
            let a = 2.0 * r * f64::from(i);
            let points = [(a, 0.0), (a + r, r), (a + 2.0 * r, 0.0)]
                .map(|(u, v)| if up { (x + v, y + u) } else { (x + u, y - v) });
            self.bow(points, 0.25);
        }
    }

    /// k = -1 in symbols, where y goes up. Only lines of the sheet have ids.
    fn write(&self, k: f64, mut ids: Option<&mut Ids>) -> String {
        let at = |p: Point| format!("{} {}", mm(p.0), mm(k * p.1));
        let sheet = ids.is_some();
        let mut tail = || match ids.as_deref_mut() {
            Some(ids) => format!("(uuid \"{}\")", ids.id()),
            None => String::new(),
        };
        let stroke = |w: f64, dash: bool| {
            let kind = if dash { "dash" } else { "default" };
            format!("(stroke (width {w}) (type {kind}))")
        };
        let filled = |fill: bool| if fill { "outline" } else { "none" };
        let line = |item: &Item| match item {
            Item::Line(points, w, dash, fill) => {
                let points: Vec<_> = points.iter().map(|&p| format!("(xy {})", at(p))).collect();
                format!(
                    "(polyline (pts {}) {} (fill (type {})) {})",
                    points.join(" "),
                    stroke(*w, *dash),
                    filled(*fill),
                    tail()
                )
            }
            Item::Ring(middle, r, w, fill, dash) => format!(
                "(circle (center {}) (radius {}) {} (fill (type {})) {})",
                at(*middle),
                mm(*r),
                stroke(*w, *dash),
                filled(*fill),
                tail()
            ),
            Item::Bow([a, b, c], w) => format!(
                "(arc (start {}) (mid {}) (end {}) {} (fill (type none)) {})",
                at(*a),
                at(*b),
                at(*c),
                stroke(*w, false),
                tail()
            ),
            Item::Text(place, text, size, to, up, bold) => {
                let angle = match (up, sheet) {
                    (false, _) => 0,
                    (true, true) => 90,
                    (true, false) => 900,
                };
                let just = match *to {
                    "middle" => String::new(),
                    to => format!(" (justify {to})"),
                };
                format!(
                    "(text {} (at {} {angle}) (effects (font (size {size:?} {size:?}) (thickness {:.3}) (italic yes)){just}) {})",
                    q(text),
                    at(*place),
                    size * if *bold { 0.18 } else { 0.11 },
                    tail()
                )
            }
        };
        self.0.iter().map(line).collect::<Vec<_>>().join("\n")
    }
}

// ---------------------------------------------------------------- the sheet

struct Unit {
    x: i32,
    y: i32,
    pen: Pen,
    pins: Vec<Pin>,
    label: Option<Label>,
    lines: Vec<String>,
}

#[derive(Default)]
pub struct Sheet {
    name: &'static str,
    paper: &'static str,
    pub w: i32,
    pub h: i32,
    pub title: String,
    names: Vec<(String, Vec<(String, String)>)>,
    values: HashMap<String, String>,
    types: HashMap<String, HashMap<String, String>>,
    source: Nets,
    net: HashMap<(String, String), String>,
    alone: HashSet<(String, String)>,
    flags: Vec<&'static str>,
    /// Parts drawn in several pieces, these get a letter.
    many: HashSet<String>,
    units: Vec<(String, Vec<Unit>)>,
    pins: Vec<(String, Cell, char)>,
    wires: Vec<(String, Vec<(Cell, u8)>)>,
    nc: Vec<Cell>,
    power: Vec<(String, i32, i32, char, Pen)>,
    pub decor: Pen,
    hard: HashMap<Cell, String>,
    own: HashMap<Cell, String>,
    soft: HashMap<Cell, f64>,
    boxes: Vec<([f64; 4], String)>,
    /// Cells in the order of their first line, each with its nets and their directions.
    used: Vec<(Cell, Vec<(String, u8)>)>,
    index: HashMap<Cell, usize>,
    log: String,
    /// The first thing that makes the drawing impossible.
    fault: Option<String>,
}

fn bit(d: Cell) -> u8 {
    match d {
        (1, 0) => 1,
        (-1, 0) => 2,
        (0, 1) => 4,
        _ => 8,
    }
}

/// Smallest first: (cost and guess, cost, cell, way).
struct Step(f64, f64, Cell, Option<Cell>);

impl Ord for Step {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (o.0.total_cmp(&self.0))
            .then_with(|| o.1.total_cmp(&self.1))
            .then_with(|| (o.2, o.3).cmp(&(self.2, self.3)))
    }
}
impl PartialOrd for Step {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl PartialEq for Step {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for Step {}

fn far(a: Cell, b: Cell) -> i32 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}

impl Sheet {
    pub fn new(
        name: &'static str,
        paper: &'static str,
        flags: &[&'static str],
        many: &HashSet<String>,
    ) -> Result<Sheet, Error> {
        let source = kicad::projects().join(format!("desk-{name}.kicad_sch"));
        let tree = Node::read(&source)?;
        let size = PAPER.iter().find(|p| p.0 == paper).ok_or("no such paper")?;
        let mut s = Sheet {
            name,
            paper,
            w: (size.1 / U) as i32,
            h: (size.2 / U) as i32,
            title: tree.first("title_block")?.first("title")?.at(1).into(),
            names: kicad::pin_names(&tree)?,
            flags: [&["GND"], flags].concat(),
            many: many.clone(),
            ..Sheet::default()
        };
        s.names.retain(|p| !p.0.starts_with('#'));
        let library = tree.first("lib_symbols")?;
        for symbol in tree.every("symbol") {
            let reference = symbol.field("Reference");
            let id = symbol.first("lib_id")?.at(1);
            let master = library
                .every("symbol")
                .find(|m| m.at(1) == id)
                .ok_or_else(|| format!("no symbol {id}"))?;
            let mut types = HashMap::new();
            for p in master.every("symbol").flat_map(|u| u.every("pin")) {
                types.insert(p.first("number")?.at(1).into(), p.at(1).into());
            }
            s.types.insert(reference.into(), types);
            s.values
                .insert(reference.into(), symbol.field("Value").into());
        }
        s.source = netlist(&source)?;
        for (net, pins) in &s.source {
            for p in pins {
                s.net.insert(p.clone(), net.clone());
                if pins.len() == 1 {
                    s.alone.insert(p.clone());
                }
            }
        }
        Ok(s)
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    fn fail(&mut self, why: String) {
        self.fault.get_or_insert(why);
    }

    fn warn(&mut self, what: String) {
        let _ = writeln!(self.log, "  {}: {what}", self.name);
    }

    pub fn net_of(&mut self, reference: &str, number: &str) -> String {
        match self.net.get(&(reference.into(), number.into())) {
            Some(net) => net.clone(),
            None => {
                self.fail(format!("{reference}: pin {number} is in no net"));
                String::new()
            }
        }
    }

    /// The first of the pins 1 and 2 that lies on that net.
    pub fn end_on(&mut self, reference: &str, net: &str) -> &'static str {
        for n in ["1", "2"] {
            if self.net_of(reference, n) == net {
                return n;
            }
        }
        self.fail(format!("{reference}: no pin on {net}"));
        "1"
    }

    fn pin_list(&mut self, reference: &str) -> Vec<(String, String)> {
        match self.names.iter().find(|p| p.0 == reference) {
            Some(p) => p.1.clone(),
            None => {
                self.fail(format!("no part {reference}"));
                vec![]
            }
        }
    }

    pub fn name_of(&mut self, reference: &str, number: &str) -> String {
        match self.pin_list(reference).into_iter().find(|p| p.0 == number) {
            Some(p) => p.1,
            None => {
                self.fail(format!("{reference}: no pin {number}"));
                String::new()
            }
        }
    }

    /// The number of the pin with that name.
    pub fn number_of(&mut self, reference: &str, name: &str) -> String {
        let pins = self.pin_list(reference);
        match pins.into_iter().rev().find(|p| p.1 == name) {
            Some(p) => p.0,
            None => {
                self.fail(format!("{reference}: no pin {name}"));
                String::new()
            }
        }
    }

    /// The first pin that is not this one.
    pub fn other(&mut self, reference: &str, number: &str) -> String {
        let pins = self.pin_list(reference);
        match pins.into_iter().find(|p| p.0 != number) {
            Some(p) => p.0,
            None => {
                self.fail(format!("{reference}: no second pin"));
                String::new()
            }
        }
    }

    pub fn is_flag(&self, net: &str) -> bool {
        self.flags.contains(&net)
    }

    pub fn value_of(&mut self, reference: &str) -> String {
        match self.values.get(reference) {
            Some(v) => v.clone(),
            None => {
                self.fail(format!("no part {reference}"));
                String::new()
            }
        }
    }

    /// A body: no line inside, and no second body.
    pub fn block(&mut self, [x0, y0, x1, y1]: [f64; 4], what: &str) {
        for x in x0.ceil() as i32..=x1.floor() as i32 {
            for y in y0.ceil() as i32..=y1.floor() as i32 {
                let there = self.hard.entry((x, y)).or_insert_with(|| what.into());
                if there != what {
                    let there = there.clone();
                    self.warn(format!("{what} lies on {there} at {x}, {y}"));
                }
            }
        }
    }

    /// Keeps lines away from the letters.
    pub fn words(&mut self, x: f64, y: f64, text: &str, size: f64, to: &str) {
        let n = text.chars().count() as f64 * size * WIDE / U;
        let h = size / U / 2.0;
        let x0 = match to {
            "right" => x - n,
            "middle" => x - n / 2.0,
            _ => x,
        };
        let area = [x0, y - h, x0 + n, y + h];
        let mut clashes = vec![];
        for ([a, b, c, d], other) in &self.boxes {
            if *a < area[2] - 0.05
                && area[0] < c - 0.05
                && *b < area[3] - 0.05
                && area[1] < d - 0.05
            {
                clashes.push(format!("\"{text}\" lies on \"{other}\" at {x}, {y}"));
            }
        }
        for clash in clashes {
            self.warn(clash);
        }
        self.boxes.push((area, text.into()));
        for cx in (area[0] - 0.1).floor() as i32 + 1..(area[2] + 0.1).ceil() as i32 {
            for cy in (area[1] - 0.2).floor() as i32 + 1..(area[3] + 0.2).ceil() as i32 {
                self.soft.insert((cx, cy), 14.0);
            }
        }
    }

    /// `body`: box from the middle.
    #[allow(clippy::too_many_arguments)]
    pub fn unit(
        &mut self,
        reference: &str,
        x: i32,
        y: i32,
        pen: Pen,
        pins: &[Pin],
        body: [f64; 4],
        label: Option<Label>,
        show: bool,
    ) {
        let at = match self.units.iter().position(|u| u.0 == reference) {
            Some(at) => at,
            None => {
                self.units.push((reference.into(), vec![]));
                self.units.len() - 1
            }
        };
        let mut written = vec![];
        for (numbers, px, py, way) in pins {
            let numbers: Vec<&str> = numbers.split('+').collect();
            let nets: BTreeSet<String> =
                numbers.iter().map(|n| self.net_of(reference, n)).collect();
            if nets.len() > 1 {
                self.fail(format!(
                    "{} {reference}: pins {numbers:?} belong to {nets:?}",
                    self.name
                ));
            }
            let net = nets.into_iter().next().unwrap_or_default();
            self.pin(reference, numbers[0], net, (x + px, y + py), *way);
            written.extend(numbers.iter().map(|n| pin(n, *px, *py, *way)));
        }
        let (fx, fy) = (f64::from(x), f64::from(y));
        self.block(
            [fx + body[0], fy + body[1], fx + body[2], fy + body[3]],
            reference,
        );
        for &(_, px, py, way) in pins {
            // no line across the leads either
            let (dx, dy) = step(way);
            let (mut cx, mut cy) = (px - dx, py - dy);
            loop {
                let (u, v) = (f64::from(cx), f64::from(cy));
                let near = body[0] - 6.0 < u
                    && u < body[2] + 6.0
                    && body[1] - 6.0 < v
                    && v < body[3] + 6.0;
                let inside = body[0] <= u && u <= body[2] && body[1] <= v && v <= body[3];
                if !near || inside {
                    break;
                }
                self.hard
                    .entry((x + cx, y + cy))
                    .or_insert_with(|| reference.into());
                (cx, cy) = (cx - dx, cy - dy);
            }
        }
        let mut lines = vec![];
        if let Some((lx, ly, mut to)) = label {
            let first = self.units[at].1.len();
            let text = if show && first == 0 {
                value(reference, &self.value_of(reference))
            } else {
                String::new()
            };
            let mut shown = reference.to_owned();
            if self.many.contains(reference) {
                shown.push(char::from(b'A' + first as u8));
            }
            // "4,7 kΩ 1%" gets a line of its own for what follows the unit
            let cut = text
                .char_indices()
                .find(|&(i, c)| "ΩFH".contains(c) && text[i + c.len_utf8()..].starts_with(' '))
                .map(|(i, c)| i + c.len_utf8());
            lines = match cut {
                Some(i) if to != "middle" && to != "row" => {
                    vec![shown, text[..i].into(), text[i + 1..].into()]
                }
                _ => vec![shown, text],
            };
            lines.retain(|s| !s.is_empty());
            if to == "row" {
                (lines, to) = (vec![lines.join("  ")], "middle");
            }
            for (i, s) in lines.iter().enumerate() {
                self.words(fx + lx, fy + ly + i as f64 * LINE, s, TEXT, to);
            }
        }
        self.units[at].1.push(Unit {
            x,
            y,
            pen,
            pins: written,
            label,
            lines,
        });
    }

    fn pin(&mut self, reference: &str, number: &str, net: String, cell: Cell, way: char) {
        let at = format!("({}, {})", cell.0, cell.1);
        if let Some(other) = self.own.get(&cell).filter(|o| **o != net) {
            let what = format!("pin {reference}.{number} touches {other} at {at}");
            self.warn(what);
        }
        if let Some(body) = self.hard.get(&cell) {
            let what = format!("pin {reference}.{number} ends in {body} at {at}");
            self.warn(what);
        }
        self.own.insert(cell, net.clone());
        if self.alone.contains(&(reference.into(), number.into())) {
            self.nc.push(cell);
        } else if self.is_flag(&net) {
            self.flag(net, cell, way);
        } else {
            let (dx, dy) = step(way);
            self.own
                .entry((cell.0 + dx, cell.1 + dy))
                .or_insert_with(|| net.clone());
            self.pins.push((net, cell, way));
        }
    }

    /// The end of a lead: the chassis, or a terminal with the name of the supply.
    fn flag(&mut self, net: String, (x, y): Cell, way: char) {
        if self
            .power
            .iter()
            .any(|p| p.0 == net && (p.1, p.2) == (x, y))
        {
            return;
        }
        let (mut pen, (dx, dy)) = (Pen::default(), step(way));
        let (fx, fy) = (f64::from(dx), f64::from(dy));
        if net == "GND" {
            if way == 'U' {
                self.fail(format!("{}: ground points up at {x}, {y}", self.name));
            }
            if dx != 0 {
                pen.line(&[(0.0, 0.0), (fx * 0.6, 0.0), (fx * 0.6, 0.6)]);
            } else {
                pen.line(&[(0.0, 0.0), (0.0, 0.6)]);
            }
            pen.wide(&[(fx * 0.6 - 0.55, 0.6), (fx * 0.6 + 0.55, 0.6)], 0.7);
        } else {
            pen.line(&[(0.0, 0.0), (fx * 0.7, fy * 0.7)]);
            pen.ring(fx * 0.9, fy * 0.9, 0.2);
            let (u, v, to) = match way {
                'R' => (fx * 1.35, 0.0, "left"),
                'L' => (fx * 1.35, 0.0, "right"),
                _ => (0.0, fy * 1.6, "middle"),
            };
            pen.text(u, v, &net, TEXT, to, false);
            self.words(f64::from(x) + u, f64::from(y) + v, &net, TEXT, to);
        }
        self.hard
            .entry((x + dx, y + dy))
            .or_insert_with(|| net.clone());
        self.power.push((net, x, y, way, pen));
    }

    pub fn note(&mut self, x: f64, y: f64, text: &str, size: f64, to: &'static str) {
        self.decor.text(x, y, text, size, to, false);
        self.words(x, y, text, size, to);
    }

    /// A note in the usual size.
    pub fn head(&mut self, x: i32, y: i32, text: &str) {
        self.note(f64::from(x), f64::from(y), text, 2.0, "left");
    }

    // ------------------------------------------------------------ routing

    fn cell_mut(&mut self, cell: Cell) -> &mut Vec<(String, u8)> {
        let used = &mut self.used;
        let i = *self.index.entry(cell).or_insert_with(|| {
            used.push((cell, vec![]));
            used.len() - 1
        });
        &mut used[i].1
    }

    fn lines_at(&self, cell: Cell) -> &[(String, u8)] {
        self.index.get(&cell).map_or(&[], |&i| &self.used[i].1)
    }

    fn join(&mut self, net: &str, cell: Cell, d: Cell) {
        let there = self.cell_mut(cell);
        match there.iter_mut().find(|n| n.0 == net) {
            Some(n) => n.1 |= bit(d),
            None => there.push((net.into(), bit(d))),
        }
    }

    pub fn route(&mut self) -> Done {
        let mut nets: Vec<(&str, Vec<Cell>)> = vec![];
        let mut places: HashMap<&str, usize> = HashMap::new();
        let pins = std::mem::take(&mut self.pins);
        for (net, cell, _) in &pins {
            let i = *places.entry(net).or_insert_with(|| {
                nets.push((net, vec![]));
                nets.len() - 1
            });
            if !nets[i].1.contains(cell) {
                nets[i].1.push(*cell);
            }
        }
        nets.retain(|n| n.1.len() > 1);
        nets.sort_by_cached_key(|(name, cells)| {
            let width = |f: fn(&Cell) -> i32| {
                cells.iter().map(f).max().unwrap_or(0) - cells.iter().map(f).min().unwrap_or(0)
            };
            (width(|c| c.0) + width(|c| c.1), name.to_string())
        });
        // later passes draw each line again, now that all others are known
        for _ in 0..3 {
            for (net, cells) in &nets {
                for cell in &mut self.used {
                    cell.1.retain(|n| n.0 != *net);
                }
                let mut tree = HashSet::from([cells[0]]);
                let mut rest = cells[1..].to_vec();
                while let Some(i) = (0..rest.len())
                    .min_by_key(|&i| tree.iter().map(|&t| far(rest[i], t)).min().unwrap_or(0))
                {
                    let goal = rest.remove(i);
                    if tree.contains(&goal) {
                        continue;
                    }
                    let path = self
                        .path(net, &tree, goal)
                        .ok_or_else(|| format!("{}: no way for {net} to {goal:?}", self.name))?;
                    for pair in path.windows(2) {
                        let (a, b) = (pair[0], pair[1]);
                        self.join(net, a, (b.0 - a.0, b.1 - a.1));
                        self.join(net, b, (a.0 - b.0, a.1 - b.1));
                    }
                    tree.extend(path);
                }
            }
        }
        self.wires.clear();
        let mut places: HashMap<&String, usize> = HashMap::new();
        for (cell, there) in &self.used {
            for (net, ways) in there {
                let i = *places.entry(net).or_insert_with(|| {
                    self.wires.push((net.clone(), vec![]));
                    self.wires.len() - 1
                });
                self.wires[i].1.push((*cell, *ways));
            }
        }
        drop(nets);
        self.pins = pins;
        Ok(())
    }

    fn path(&self, net: &str, tree: &HashSet<Cell>, goal: Cell) -> Option<Vec<Cell>> {
        let guess = |c: Cell| f64::from(far(c, goal));
        let mut heap: BinaryHeap<Step> =
            tree.iter().map(|&c| Step(guess(c), 0.0, c, None)).collect();
        let mut best: HashMap<(Cell, Option<Cell>), f64> =
            tree.iter().map(|&c| ((c, None), 0.0)).collect();
        let mut back = HashMap::new();
        while let Some(Step(_, cost, cell, way)) = heap.pop() {
            if best[&(cell, way)] < cost {
                continue;
            }
            if cell == goal {
                let (mut out, mut state) = (vec![cell], (cell, way));
                while let Some(&before) = back.get(&state) {
                    state = before;
                    out.push(state.0);
                }
                out.reverse();
                return Some(out);
            }
            let crossing = way.is_some() && self.lines_at(cell).iter().any(|n| n.0 != net);
            for d in WAYS.map(step) {
                if way.is_some_and(|w| d == (-w.0, -w.1) || crossing && d != w) {
                    continue;
                }
                let new = (cell.0 + d.0, cell.1 + d.1);
                if !(1..self.w - 1).contains(&new.0)
                    || !(1..self.h - 1).contains(&new.1)
                    || self.hard.contains_key(&new)
                    || self.own.get(&new).is_some_and(|o| o != net)
                {
                    continue;
                }
                let turn = if way.is_some_and(|w| d != w) {
                    2.5
                } else {
                    0.0
                };
                let mut price = 1.0 + self.soft.get(&new).unwrap_or(&0.0) + turn;
                let mut others = self.lines_at(new).iter().filter(|n| n.0 != net);
                if let Some(&(_, ways)) = others.next() {
                    // only straight across another line, never along it or onto its corner
                    let along = bit(d) | bit((-d.0, -d.1));
                    let straight = ways == 3 || ways == 12;
                    if others.next().is_some() || !straight || ways & along != 0 || new == goal {
                        continue;
                    }
                    price += 3.0;
                }
                let side = (d.1, d.0);
                for s in [1, -1] {
                    // room between lines that run side by side
                    let beside = (new.0 + side.0 * s, new.1 + side.1 * s);
                    let along = bit(d) | bit((-d.0, -d.1));
                    if (self.lines_at(beside).iter()).any(|n| n.0 != net && n.1 & along != 0) {
                        price += 0.6;
                    }
                }
                let total = cost + price;
                if total < *best.get(&(new, Some(d))).unwrap_or(&1e9) {
                    best.insert((new, Some(d)), total);
                    back.insert((new, Some(d)), (cell, way));
                    heap.push(Step(total + guess(new), total, new, Some(d)));
                }
            }
        }
        None
    }

    // ------------------------------------------------------------ writing

    fn write(&self, path: &Path) -> Done {
        let mut ids = Ids(self.name, 0);
        let root = ids.id();
        let project = path.file_stem().unwrap_or_default().to_string_lossy();
        let (mut libs, mut out) = (vec![], vec![]);
        let font = "(effects (font (size 1 1))";
        for (reference, units) in &self.units {
            let mut text = vec![format!(
                "(symbol \"retro:{reference}\" (pin_numbers (hide yes)) (pin_names (offset 0) (hide yes)) (exclude_from_sim no) (in_bom yes) (on_board yes)\n{}",
                props(reference, "", (0, 0), None, &[])
            )];
            for (i, unit) in units.iter().enumerate() {
                text.push(format!(
                    "(symbol \"{reference}_{}_1\" {}",
                    i + 1,
                    unit.pen.write(-1.0, None)
                ));
                for (n, px, py, way) in &unit.pins {
                    let angle = match way {
                        'R' => 180,
                        'L' => 0,
                        'U' => 270,
                        _ => 90,
                    };
                    let kind = self.types.get(reference).and_then(|t| t.get(n));
                    let names = self.names.iter().find(|p| p.0 == *reference);
                    let name = names.and_then(|p| p.1.iter().find(|p| p.0 == *n));
                    let (Some(kind), Some((_, name))) = (kind, name) else {
                        return Err(format!("{reference}: no pin {n}").into());
                    };
                    text.push(format!(
                        "(pin {kind} line (at {} {} {angle}) (length 0) (name {} {font})) (number {} {font})))",
                        mm(f64::from(*px)),
                        mm(f64::from(-py)),
                        q(name),
                        q(n)
                    ));
                }
                text.push(")".into());
            }
            libs.push(text.join("\n") + ")");
            let Some(written) = self.values.get(reference) else {
                return Err(format!("no part {reference}").into());
            };
            for (i, unit) in units.iter().enumerate() {
                let props = props(
                    reference,
                    &value(reference, written),
                    (unit.x, unit.y),
                    unit.label,
                    &unit.lines,
                );
                let pins: Vec<&str> = unit.pins.iter().map(|p| p.0.as_str()).collect();
                out.push(instance(
                    &mut ids,
                    (&root, &project),
                    &format!("retro:{reference}"),
                    reference,
                    i + 1,
                    (unit.x, unit.y),
                    &props,
                    &pins,
                ));
            }
        }
        let mut shapes = HashSet::new();
        for (i, (net, x, y, way, pen)) in self.power.iter().enumerate() {
            let shape = format!("{net}_{way}").replace('/', "_");
            if shapes.insert((net, way)) {
                let hidden = format!(
                    "(property \"Reference\" \"#PWR\" (at 0 0 0) {font} (hide yes))) (property \"Value\" {} (at 0 0 0) {font} (hide yes)))",
                    q(net)
                );
                libs.push(format!(
                    "(symbol {} (power) (pin_numbers (hide yes)) (pin_names (offset 0) (hide yes)) (exclude_from_sim no) (in_bom no) (on_board yes) {hidden}\n(symbol {} {} (pin power_in line (at 0 0 0) (length 0) (name {} {font})) (number \"1\" {font})))))",
                    q(&format!("retro:{shape}")),
                    q(&format!("{shape}_1_1")),
                    pen.write(-1.0, None),
                    q(net)
                ));
            }
            let reference = format!("#PWR{:03}", i + 1);
            let place = format!("{} {}", mm(f64::from(*x)), mm(f64::from(*y)));
            let hidden = format!(
                "(property \"Reference\" \"{reference}\" (at {place} 0) {font} (hide yes))) (property \"Value\" {} (at {place} 0) {font} (hide yes)))",
                q(net)
            );
            out.push(instance(
                &mut ids,
                (&root, &project),
                &format!("retro:{shape}"),
                &reference,
                1,
                (*x, *y),
                &hidden,
                &["1"],
            ));
        }
        let place = |c: Cell| format!("{} {}", mm(f64::from(c.0)), mm(f64::from(c.1)));
        for &cell in &self.nc {
            out.push(format!(
                "(no_connect (at {}) (uuid \"{}\"))",
                place(cell),
                ids.id()
            ));
        }
        let mut ends: HashMap<Cell, u32> = HashMap::new();
        for (_, cell, _) in &self.pins {
            *ends.entry(*cell).or_default() += 1;
        }
        for (_, cells) in &self.wires {
            let ways_of: HashMap<Cell, u8> = cells.iter().copied().collect();
            for &(cell, ways) in cells {
                let lines = ways.count_ones();
                let straight = (ways == 3 || ways == 12) && !ends.contains_key(&cell);
                if lines + ends.get(&cell).unwrap_or(&0) > 2 {
                    out.push(format!(
                        "(junction (at {}) (diameter 1.1) (color 0 0 0 0) (uuid \"{}\"))",
                        place(cell),
                        ids.id()
                    ));
                }
                if straight {
                    continue;
                }
                // Right before down: the order in which Python walks this set.
                for d in [(1, 0), (0, 1)] {
                    if ways & bit(d) == 0 {
                        continue;
                    }
                    let mut end = cell;
                    loop {
                        end = (end.0 + d.0, end.1 + d.1);
                        let through = bit(d) | bit((-d.0, -d.1));
                        if ways_of.get(&end) != Some(&through) || ends.contains_key(&end) {
                            break;
                        }
                    }
                    out.push(format!(
                        "(wire (pts (xy {}) (xy {})) (stroke (width 0) (type default)) (uuid \"{}\"))",
                        place(cell),
                        place(end),
                        ids.id()
                    ));
                }
            }
        }
        out.push(self.decor.write(1.0, Some(&mut ids)));
        let text = format!(
            "(kicad_sch (version 20231120) (generator \"retro\") (uuid \"{root}\") (paper \"{}\") (title_block (title {}))\n(lib_symbols\n{})\n{}\n(sheet_instances (path \"/\" (page \"1\"))))\n",
            self.paper,
            q(&self.title),
            libs.join("\n"),
            out.join("\n")
        );
        std::fs::write(path, text)?;
        let settings = json!({
            "erc": {"rule_severities": {"lib_symbol_issues": "ignore"}},
            "meta": {"filename": format!("{project}.kicad_pro"), "version": 3},
            "schematic": {"drawing": {"default_line_thickness": 9.0}},
        });
        let settings = serde_json::to_string_pretty(&settings)? + "\n";
        std::fs::write(path.with_extension("kicad_pro"), settings)?;
        Ok(())
    }

    /// The same connections as the source, and nothing for ERC.
    fn check(&mut self, path: &Path) -> Result<bool, Error> {
        let same = |nets: &Nets| -> BTreeSet<BTreeSet<(String, String)>> {
            nets.iter().map(|n| n.1.clone()).collect()
        };
        let (ours, theirs) = (same(&netlist(path)?), same(&self.source));
        for (word, a, b) in [
            ("only in the source", &theirs, &ours),
            ("only in the drawing", &ours, &theirs),
        ] {
            for pins in a.difference(b) {
                let pins: Vec<_> = pins.iter().map(|p| format!("{}.{}", p.0, p.1)).collect();
                let _ = writeln!(self.log, "  {}, {word}: {}", self.name, pins.join(" "));
            }
        }
        let report = path.with_extension("json");
        kicad::cli(&[&"sch", &"erc", &"--format", &"json", &"-o", &report, &path])?;
        let erc: Value = serde_json::from_str(&std::fs::read_to_string(&report)?)?;
        std::fs::remove_file(&report)?;
        let mut faults = 0;
        let sheets = erc["sheets"]
            .as_array()
            .ok_or("ERC report without sheets")?;
        for v in sheets
            .iter()
            .filter_map(|s| s["violations"].as_array())
            .flatten()
        {
            faults += 1;
            let word = |v: &Value| v.as_str().unwrap_or_default().to_owned();
            let items: Vec<_> = (v["items"].as_array().into_iter().flatten())
                .map(|i| word(&i["description"]))
                .collect();
            let _ = writeln!(
                self.log,
                "  {}, ERC: {}: {} {}",
                self.name,
                word(&v["type"]),
                word(&v["description"]),
                items.join("; ")
            );
        }
        Ok(ours == theirs && faults == 0)
    }

    fn missing(&self) -> Vec<String> {
        let mut out = vec![];
        for (reference, pins) in &self.names {
            let units = self.units.iter().find(|u| u.0 == *reference);
            for (n, _) in pins {
                let drawn =
                    units.is_some_and(|u| u.1.iter().any(|u| u.pins.iter().any(|p| p.0 == *n)));
                if !drawn {
                    out.push(format!("{reference}.{n}"));
                }
            }
        }
        out
    }
}

fn props(
    reference: &str,
    text: &str,
    (x, y): Cell,
    label: Option<Label>,
    rows: &[String],
) -> String {
    let (x, y) = (f64::from(x), f64::from(y));
    let mut spot = [(x, y); 3];
    let (mut hide, mut just) = (["(hide yes)"; 2], String::new());
    if let Some((lx, ly, to)) = label.filter(|_| !rows.is_empty()) {
        if to != "row" && to != "middle" {
            just = format!(" (justify {to})");
        }
        spot = [0.0, 1.0, 2.0].map(|i| (x + lx, y + ly + i * LINE));
        hide = ["", "(hide yes)"];
    }
    let prop = |name: &str, val: &str, at: Point, hidden: &str| {
        format!(
            "(property {} {} (at {} {} 0) (effects (font (size {TEXT} {TEXT}) (thickness {:.3}) (italic yes)){just} {hidden}))",
            q(name),
            q(val),
            mm(at.0),
            mm(at.1),
            TEXT * 0.11
        )
    };
    match rows {
        // both in one line: a field of its own shows them
        [row] if row.contains("  ") => {
            prop("Reference", reference, spot[0], "(hide yes)")
                + &prop("Value", text, spot[0], "(hide yes)")
                + &prop("Shown", row, spot[0], "")
        }
        _ => {
            let value_hidden = if rows.len() == 2 { "" } else { "(hide yes)" };
            let mut out = prop("Reference", reference, spot[0], hide[0])
                + &prop("Value", text, spot[1], value_hidden);
            if let [_, second, third] = rows {
                out += &prop("Shown", third, spot[2], "");
                out += &prop("Shown value", second, spot[1], "");
            }
            out
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn instance(
    ids: &mut Ids,
    (root, project): (&str, &str),
    lib: &str,
    reference: &str,
    unit: usize,
    (x, y): Cell,
    props: &str,
    pins: &[&str],
) -> String {
    let mut out = format!(
        "(symbol (lib_id {}) (at {} {} 0) (unit {unit}) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (uuid \"{}\") {props}",
        q(lib),
        mm(f64::from(x)),
        mm(f64::from(y)),
        ids.id()
    );
    for n in pins {
        let _ = write!(out, "(pin {} (uuid \"{}\"))", q(n), ids.id());
    }
    let _ = write!(
        out,
        "(instances (project {} (path \"/{root}\" (reference {}) (unit {unit})))))",
        q(project),
        q(reference)
    );
    out
}

// ---------------------------------------------------------------- the command

/// Draws one board and says whether it passed the checks.
fn draw_one(name: &'static str, out: &Path, theme: &str, log: &mut String) -> Result<bool, Error> {
    let build = |many: &HashSet<String>| -> Result<Sheet, Error> {
        let mut s = retro_sheets::sheet(name, many)?;
        caption(&mut s);
        match s.fault.take() {
            Some(why) => Err(why.into()),
            None => Ok(s),
        }
    };
    // Two rounds: the first one finds out which parts are drawn in several pieces
    let first = build(&HashSet::new())?;
    let many = first.units.into_iter().filter(|u| u.1.len() > 1);
    let mut s = build(&many.map(|u| u.0).collect())?;
    let missing = s.missing();
    if !missing.is_empty() {
        log.push_str(&s.log);
        let _ = writeln!(log, "  {name}: not drawn: {}", missing.join(" "));
        return Ok(false);
    }
    let routed = s.route();
    log.push_str(&std::mem::take(&mut s.log));
    routed?;
    let dir = tempfile::tempdir_in(out)?;
    let new = dir.path().join(format!("desk-{name}.kicad_sch"));
    s.write(&new)?;
    let good = s.check(&new);
    log.push_str(&s.log);
    let good = good?;
    // KiCad looks for colour themes only in its own settings: give it private ones
    let config = dir.path().join("config");
    for version in ["", "11.0"] {
        let colors = config.join(version).join("colors");
        std::fs::create_dir_all(&colors)?;
        std::fs::write(colors.join("retro.json"), theme)?;
    }
    let pdf = new.with_extension("pdf");
    kicad::cli_with(
        Some(&config),
        &[
            &"sch",
            &"export",
            &"pdf",
            &"--theme",
            &"retro",
            &"--exclude-drawing-sheet",
            &"--exclude-pdf-property-popups",
            &"-o",
            &pdf,
            &new,
        ],
    )?;
    let to: PathBuf = if good {
        out.into()
    } else {
        std::env::temp_dir()
    };
    for suffix in ["kicad_sch", "kicad_pro", "pdf"] {
        let file = format!("desk-{name}.{suffix}");
        // a copy, the temp folder may be on another disk
        std::fs::copy(dir.path().join(&file), to.join(&file))?;
    }
    let _ = if good {
        writeln!(log, "{name}: drawn, connections and ERC good")
    } else {
        let file = to.join(format!("desk-{name}.pdf"));
        writeln!(log, "{name}: REFUSED, look at {}", file.display())
    };
    Ok(good)
}

pub fn draw(names: &[String], out: &Path) -> Done {
    std::fs::create_dir_all(out)?;
    let theme = std::fs::read_to_string(kicad::pcb().join("retro/retro.json"))?;
    serde_json::from_str::<Value>(&theme)?;
    let names: Vec<&'static str> = if names.is_empty() {
        retro_sheets::NAMES.to_vec()
    } else {
        let known = names.iter().map(|n| kicad::known(n));
        known.collect::<Result<_, _>>()?
    };
    let done: Vec<_> = std::thread::scope(|scope| {
        let theme = &theme;
        let threads: Vec<_> = names
            .iter()
            .map(|&name| {
                scope.spawn(move || {
                    let mut log = String::new();
                    let good = draw_one(name, out, theme, &mut log).map_err(|e| e.to_string());
                    (log, good)
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join()).collect()
    });
    let mut bad = vec![];
    for (name, result) in names.iter().zip(done) {
        let (log, good) = result.map_err(|_| format!("{name}: the drawing crashed"))?;
        print!("{log}");
        if !good? {
            bad.push(*name);
        }
    }
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("not good: {}", bad.join(" ")).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_as_on_the_drawing() {
        for (reference, text, shown) in [
            ("R1", "4k7 1%", "4,7 kΩ 1%"),
            ("R2", "10k", "10 kΩ"),
            ("R3", "0R1", "0,1 RΩ"),
            ("RN2", "4x 10k", "4x 10 kΩ"),
            ("C1", "4u7 25V", "4,7 µF 25 V"),
            ("C2", "100n", "100 nF"),
            ("L1", "4u7 2.5A", "4,7 µH 2,5 A"),
            ("R4", "10K", "10 ΩK"),
            ("R5", "1kx", "1kx"),
            ("D1", "4k7", "4k7"),
        ] {
            assert_eq!(value(reference, text), shown, "{reference} {text}");
        }
    }

    #[test]
    fn a_line_goes_around_a_body() {
        let mut s = Sheet {
            w: 40,
            h: 40,
            ..Sheet::default()
        };
        for cell in [(5, 10), (25, 10)] {
            s.pins.push(("N".into(), cell, 'R'));
        }
        s.block([12.0, 5.0, 18.0, 15.0], "U1");
        s.route().expect("a way");
        let cells = &s.wires[0].1;
        assert!(cells.iter().any(|c| c.0 == (25, 10)));
        assert!(cells.iter().all(|c| !s.hard.contains_key(&c.0)));
    }
}
