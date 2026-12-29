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

use super::kicad::{self, Name, Node, PinName, Pins};
use super::retro_sheets::{self, caption};
use crate::{Done, Error};

const U: f64 = 2.54; // one step of the grid in mm, all places are in steps
/// The size of a sheet.
#[derive(Clone, Copy, Debug)]
pub enum Paper {
    A1,
    A2,
    A3,
    A4,
}

impl Paper {
    /// Width and height in mm.
    fn size(self) -> (f64, f64) {
        match self {
            Self::A4 => (297.0, 210.0),
            Self::A3 => (420.0, 297.0),
            Self::A2 => (594.0, 420.0),
            Self::A1 => (841.0, 594.0),
        }
    }
}

/// Where a lead or a current goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    Right,
    Left,
    Down,
    Up,
}

impl Way {
    fn letter(self) -> char {
        match self {
            Self::Right => 'R',
            Self::Left => 'L',
            Self::Down => 'D',
            Self::Up => 'U',
        }
    }

    pub fn upright(self) -> bool {
        matches!(self, Self::Down | Self::Up)
    }

    /// One step that way.
    pub fn step(self) -> Cell {
        match self {
            Self::Right => (1, 0),
            Self::Left => (-1, 0),
            Self::Down => (0, 1),
            Self::Up => (0, -1),
        }
    }
}

/// Which part of a text stands at its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Middle,
    Right,
}

impl Align {
    /// As KiCad writes it. The middle is what it does without a word.
    fn justify(self) -> &'static str {
        match self {
            Self::Left => " (justify left)",
            Self::Middle => "",
            Self::Right => " (justify right)",
        }
    }
}
pub const SMALL: f64 = 1.3; // height of letters in mm
pub const TEXT: f64 = 1.6;
const LINE: f64 = 0.95;
const WIDE: f64 = 0.95; // width of a letter against its height, a little more than KiCad draws
const WAYS: [Way; 4] = [Way::Right, Way::Left, Way::Down, Way::Up];

pub type Cell = (i32, i32);
type Point = (f64, f64);

/// A pin of a part on a board.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct PinId {
    reference: String,
    number: String,
}

fn pin_id(reference: &str, number: &str) -> PinId {
    PinId {
        reference: reference.into(),
        number: number.into(),
    }
}

#[derive(Debug)]
struct Net {
    name: String,
    pins: BTreeSet<PinId>,
}

pub struct Pin {
    /// Like "1+2".
    pub numbers: String,
    /// Place from the middle of the symbol.
    pub x: i32,
    pub y: i32,
    /// Direction of the lead.
    pub way: Way,
}

/// Where the reference of a part stands, from its middle.
#[derive(Clone, Copy)]
pub struct Label {
    x: f64,
    y: f64,
    align: Align,
    /// The value stands beside it, else below.
    one_line: bool,
}

pub fn label(x: f64, y: f64, align: Align) -> Label {
    Label {
        x,
        y,
        align,
        one_line: false,
    }
}

/// Reference and value in one line.
pub fn row(x: f64, y: f64) -> Label {
    Label {
        x,
        y,
        align: Align::Middle,
        one_line: true,
    }
}

pub fn pin(numbers: &str, x: i32, y: i32, way: Way) -> Pin {
    Pin {
        numbers: numbers.into(),
        x,
        y,
        way,
    }
}

// ---------------------------------------------------------------- KiCad

fn netlist(sheet: &Path) -> Result<Vec<Net>, Error> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("n");
    kicad::cli(&[&"sch", &"export", &"netlist", &"-o", &file, &sheet])?;
    let tree = Node::read(&file)?;
    tree.first("nets")?
        .every("net")
        .map(|net| {
            let pins = net
                .every("node")
                .map(|p| Ok(pin_id(p.first("ref")?.at(1), p.first("pin")?.at(1))))
                .collect::<Result<_, Error>>()?;
            Ok(Net {
                name: net.first("name")?.at(1).into(),
                pins,
            })
        })
        .collect()
}

/// 4k7 1% -> 4,7 kΩ 1%
fn value(reference: &str, text: &str) -> Result<String, Error> {
    let letters: String = reference
        .chars()
        .take_while(char::is_ascii_uppercase)
        .collect();
    let unit = match letters.replace("RN", "R").as_str() {
        "R" => "Ω",
        "C" => "F",
        "L" => "H",
        _ => return Ok(text.into()),
    };
    let form = Regex::new(r"^(\d+x )?(\d+)([pnumkMR]?)(\d*)($|[ A-Z].*)")?;
    let Some(m) = form.captures(text) else {
        return Ok(text.into());
    };
    let group = |i| m.get(i).map_or("", |g| g.as_str());
    let spaced = Regex::new(r"(\d)([VAW])")?;
    let rest = spaced.replace_all(group(5), "$1 $2").replace('.', ",");
    let part = match group(4) {
        "" => String::new(),
        part => format!(",{part}"),
    };
    let prefix = group(3).replace('u', "µ");
    Ok(format!(
        "{}{}{part} {prefix}{unit}{rest}",
        group(1),
        group(2)
    ))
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
    Line {
        points: Vec<Point>,
        width: f64,
        dash: bool,
        fill: bool,
    },
    Ring {
        middle: Point,
        radius: f64,
        width: f64,
        fill: bool,
    },
    Bow {
        points: [Point; 3],
        width: f64,
    },
    Text {
        place: Point,
        text: String,
        size: f64,
        align: Align,
        up: bool,
        bold: bool,
    },
}

/// Lines of a symbol, or of the sheet. Places from its middle, y down.
#[derive(Default)]
pub struct Pen(Vec<Item>);

impl Pen {
    pub fn styled(&mut self, points: &[Point], width: f64, dash: bool, fill: bool) {
        self.0.push(Item::Line {
            points: points.to_vec(),
            width,
            dash,
            fill,
        });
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
        self.circle(x, y, r, 0.25);
    }

    pub fn dot(&mut self, x: f64, y: f64, r: f64) {
        self.0.push(Item::Ring {
            middle: (x, y),
            radius: r,
            width: 0.25,
            fill: true,
        });
    }

    pub fn circle(&mut self, x: f64, y: f64, r: f64, width: f64) {
        self.0.push(Item::Ring {
            middle: (x, y),
            radius: r,
            width,
            fill: false,
        });
    }

    pub fn bow(&mut self, points: [Point; 3], width: f64) {
        self.0.push(Item::Bow { points, width });
    }

    /// `up` turns the letters.
    pub fn text(&mut self, x: f64, y: f64, text: &str, size: f64, align: Align, up: bool) {
        self.0.push(Item::Text {
            place: (x, y),
            text: text.into(),
            size,
            align,
            up,
            bold: false,
        });
    }

    pub fn bold_text(&mut self, x: f64, y: f64, text: &str, size: f64, align: Align) {
        self.0.push(Item::Text {
            place: (x, y),
            text: text.into(),
            size,
            align,
            up: false,
            bold: true,
        });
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
            Item::Line {
                points,
                width: w,
                dash,
                fill,
            } => {
                let points: Vec<_> = points.iter().map(|&p| format!("(xy {})", at(p))).collect();
                format!(
                    "(polyline (pts {}) {} (fill (type {})) {})",
                    points.join(" "),
                    stroke(*w, *dash),
                    filled(*fill),
                    tail()
                )
            }
            Item::Ring {
                middle,
                radius: r,
                width: w,
                fill,
            } => format!(
                "(circle (center {}) (radius {}) {} (fill (type {})) {})",
                at(*middle),
                mm(*r),
                stroke(*w, false),
                filled(*fill),
                tail()
            ),
            Item::Bow {
                points: [a, b, c],
                width: w,
            } => format!(
                "(arc (start {}) (mid {}) (end {}) {} (fill (type none)) {})",
                at(*a),
                at(*b),
                at(*c),
                stroke(*w, false),
                tail()
            ),
            Item::Text {
                place,
                text,
                size,
                align,
                up,
                bold,
            } => {
                let angle = match (up, sheet) {
                    (false, _) => 0,
                    (true, true) => 90,
                    (true, false) => 900,
                };
                let just = align.justify();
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

/// A part with what is drawn of it.
struct Drawn {
    reference: String,
    units: Vec<Unit>,
}

/// The end of a lead that a line leads to.
struct Lead {
    net: String,
    cell: Cell,
}

/// The chassis or a terminal of a supply.
struct Flag {
    net: String,
    cell: Cell,
    way: Way,
    pen: Pen,
}

/// A net in a cell and where it goes on from there, as `bit`.
struct Crossing {
    net: String,
    ways: u8,
}

/// The cells of a line and where it goes on from each, as `bit`.
type Wire = Vec<(Cell, u8)>;

/// Letters or a body that nothing else may cover.
struct Covered {
    area: [f64; 4],
    text: String,
}

pub struct Sheet {
    name: Name,
    paper: Paper,
    pub w: i32,
    pub h: i32,
    pub title: String,
    names: Vec<Pins>,
    values: HashMap<String, String>,
    types: HashMap<String, HashMap<String, String>>,
    source: Vec<Net>,
    net: HashMap<PinId, String>,
    alone: HashSet<PinId>,
    flags: Vec<&'static str>,
    /// Parts drawn in several pieces, these get a letter.
    many: HashSet<String>,
    parts: Vec<Drawn>,
    leads: Vec<Lead>,
    wires: Vec<Wire>,
    nc: Vec<Cell>,
    power: Vec<Flag>,
    pub decor: Pen,
    hard: HashMap<Cell, String>,
    own: HashMap<Cell, String>,
    soft: HashMap<Cell, f64>,
    boxes: Vec<Covered>,
    /// Cells in the order of their first line, each with its nets and their directions.
    used: Vec<(Cell, Vec<Crossing>)>,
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

/// Smallest first.
struct Step {
    /// With the guess for the rest of the way.
    total: f64,
    cost: f64,
    cell: Cell,
    /// The direction it was reached in.
    way: Option<Cell>,
}

impl Ord for Step {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (o.total.total_cmp(&self.total))
            .then_with(|| o.cost.total_cmp(&self.cost))
            .then_with(|| (o.cell, o.way).cmp(&(self.cell, self.way)))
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
    fn empty(name: Name, paper: Paper) -> Sheet {
        let (w, h) = paper.size();
        Sheet {
            name,
            paper,
            w: (w / U) as i32,
            h: (h / U) as i32,
            title: String::new(),
            names: vec![],
            values: HashMap::new(),
            types: HashMap::new(),
            source: vec![],
            net: HashMap::new(),
            alone: HashSet::new(),
            flags: vec![],
            many: HashSet::new(),
            parts: vec![],
            leads: vec![],
            wires: vec![],
            nc: vec![],
            power: vec![],
            decor: Pen::default(),
            hard: HashMap::new(),
            own: HashMap::new(),
            soft: HashMap::new(),
            boxes: vec![],
            used: vec![],
            index: HashMap::new(),
            log: String::new(),
            fault: None,
        }
    }

    pub fn new(
        name: Name,
        paper: Paper,
        flags: &[&'static str],
        many: &HashSet<String>,
    ) -> Result<Sheet, Error> {
        let source = kicad::projects().join(format!("desk-{name}.kicad_sch"));
        let tree = Node::read(&source)?;
        let mut s = Sheet {
            title: tree.first("title_block")?.first("title")?.at(1).into(),
            names: kicad::pin_names(&tree)?,
            flags: [&["GND"], flags].concat(),
            many: many.clone(),
            ..Sheet::empty(name, paper)
        };
        s.names.retain(|p| !p.reference.starts_with('#'));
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
        for net in &s.source {
            for p in &net.pins {
                s.net.insert(p.clone(), net.name.clone());
                if net.pins.len() == 1 {
                    s.alone.insert(p.clone());
                }
            }
        }
        Ok(s)
    }

    pub fn name(&self) -> Name {
        self.name
    }

    fn fail(&mut self, why: String) {
        self.fault.get_or_insert(why);
    }

    fn warn(&mut self, what: String) {
        let _ = writeln!(self.log, "  {}: {what}", self.name);
    }

    pub fn net_of(&mut self, reference: &str, number: &str) -> String {
        match self.net.get(&pin_id(reference, number)) {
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

    fn pin_list(&mut self, reference: &str) -> Vec<PinName> {
        match self.names.iter().find(|p| p.reference == reference) {
            Some(p) => p.pins.clone(),
            None => {
                self.fail(format!("no part {reference}"));
                vec![]
            }
        }
    }

    pub fn name_of(&mut self, reference: &str, number: &str) -> String {
        match self
            .pin_list(reference)
            .into_iter()
            .find(|p| p.number == number)
        {
            Some(p) => p.name,
            None => {
                self.fail(format!("{reference}: no pin {number}"));
                String::new()
            }
        }
    }

    /// The number of the pin with that name.
    pub fn number_of(&mut self, reference: &str, name: &str) -> String {
        let pins = self.pin_list(reference);
        match pins.into_iter().rev().find(|p| p.name == name) {
            Some(p) => p.number,
            None => {
                self.fail(format!("{reference}: no pin {name}"));
                String::new()
            }
        }
    }

    /// The first pin that is not this one.
    pub fn other(&mut self, reference: &str, number: &str) -> String {
        let pins = self.pin_list(reference);
        match pins.into_iter().find(|p| p.number != number) {
            Some(p) => p.number,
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
    pub fn words(&mut self, x: f64, y: f64, text: &str, size: f64, align: Align) {
        let n = text.chars().count() as f64 * size * WIDE / U;
        let h = size / U / 2.0;
        let x0 = match align {
            Align::Right => x - n,
            Align::Middle => x - n / 2.0,
            Align::Left => x,
        };
        let area = [x0, y - h, x0 + n, y + h];
        let mut clashes = vec![];
        for Covered {
            area: [a, b, c, d],
            text: other,
        } in &self.boxes
        {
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
        self.boxes.push(Covered {
            area,
            text: text.into(),
        });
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
        let at = match self.parts.iter().position(|p| p.reference == reference) {
            Some(at) => at,
            None => {
                self.parts.push(Drawn {
                    reference: reference.into(),
                    units: vec![],
                });
                self.parts.len() - 1
            }
        };
        let mut written = vec![];
        for Pin {
            numbers,
            x: px,
            y: py,
            way,
        } in pins
        {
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
        for &Pin {
            x: px, y: py, way, ..
        } in pins
        {
            // no line across the leads either
            let (dx, dy) = way.step();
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
        if let Some(spot) = label {
            let first = self.parts[at].units.len();
            let text = if show && first == 0 {
                match value(reference, &self.value_of(reference)) {
                    Ok(text) => text,
                    Err(e) => {
                        self.fail(format!("{reference}: {e}"));
                        String::new()
                    }
                }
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
                Some(i) if spot.align != Align::Middle => {
                    vec![shown, text[..i].into(), text[i + 1..].into()]
                }
                _ => vec![shown, text],
            };
            lines.retain(|s| !s.is_empty());
            if spot.one_line {
                lines = vec![lines.join("  ")];
            }
            for (i, s) in lines.iter().enumerate() {
                let y = fy + spot.y + i as f64 * LINE;
                self.words(fx + spot.x, y, s, TEXT, spot.align);
            }
        }
        self.parts[at].units.push(Unit {
            x,
            y,
            pen,
            pins: written,
            label,
            lines,
        });
    }

    fn pin(&mut self, reference: &str, number: &str, net: String, cell: Cell, way: Way) {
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
        if self.alone.contains(&pin_id(reference, number)) {
            self.nc.push(cell);
        } else if self.is_flag(&net) {
            self.flag(net, cell, way);
        } else {
            let (dx, dy) = way.step();
            self.own
                .entry((cell.0 + dx, cell.1 + dy))
                .or_insert_with(|| net.clone());
            self.leads.push(Lead { net, cell });
        }
    }

    /// The end of a lead: the chassis, or a terminal with the name of the supply.
    fn flag(&mut self, net: String, (x, y): Cell, way: Way) {
        if self.power.iter().any(|p| p.net == net && p.cell == (x, y)) {
            return;
        }
        let (mut pen, (dx, dy)) = (Pen::default(), way.step());
        let (fx, fy) = (f64::from(dx), f64::from(dy));
        if net == "GND" {
            if way == Way::Up {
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
                Way::Right => (fx * 1.35, 0.0, Align::Left),
                Way::Left => (fx * 1.35, 0.0, Align::Right),
                _ => (0.0, fy * 1.6, Align::Middle),
            };
            pen.text(u, v, &net, TEXT, to, false);
            self.words(f64::from(x) + u, f64::from(y) + v, &net, TEXT, to);
        }
        self.hard
            .entry((x + dx, y + dy))
            .or_insert_with(|| net.clone());
        self.power.push(Flag {
            net,
            cell: (x, y),
            way,
            pen,
        });
    }

    pub fn note(&mut self, x: f64, y: f64, text: &str, size: f64, align: Align) {
        self.decor.text(x, y, text, size, align, false);
        self.words(x, y, text, size, align);
    }

    /// A note in the usual size.
    pub fn head(&mut self, x: i32, y: i32, text: &str) {
        self.note(f64::from(x), f64::from(y), text, 2.0, Align::Left);
    }

    // ------------------------------------------------------------ routing

    fn cell_mut(&mut self, cell: Cell) -> &mut Vec<Crossing> {
        let used = &mut self.used;
        let i = *self.index.entry(cell).or_insert_with(|| {
            used.push((cell, vec![]));
            used.len() - 1
        });
        &mut used[i].1
    }

    fn lines_at(&self, cell: Cell) -> &[Crossing] {
        self.index.get(&cell).map_or(&[], |&i| &self.used[i].1)
    }

    fn join(&mut self, net: &str, cell: Cell, d: Cell) {
        let there = self.cell_mut(cell);
        match there.iter_mut().find(|n| n.net == net) {
            Some(n) => n.ways |= bit(d),
            None => there.push(Crossing {
                net: net.into(),
                ways: bit(d),
            }),
        }
    }

    pub fn route(&mut self) -> Done {
        let mut nets: Vec<(&str, Vec<Cell>)> = vec![];
        let mut places: HashMap<&str, usize> = HashMap::new();
        let leads = std::mem::take(&mut self.leads);
        for Lead { net, cell } in &leads {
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
                    cell.1.retain(|n| n.net != *net);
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
            for Crossing { net, ways } in there {
                let i = *places.entry(net).or_insert_with(|| {
                    self.wires.push(vec![]);
                    self.wires.len() - 1
                });
                self.wires[i].push((*cell, *ways));
            }
        }
        drop(nets);
        self.leads = leads;
        Ok(())
    }

    fn path(&self, net: &str, tree: &HashSet<Cell>, goal: Cell) -> Option<Vec<Cell>> {
        let guess = |c: Cell| f64::from(far(c, goal));
        let mut heap: BinaryHeap<Step> = tree
            .iter()
            .map(|&cell| Step {
                total: guess(cell),
                cost: 0.0,
                cell,
                way: None,
            })
            .collect();
        let mut best: HashMap<(Cell, Option<Cell>), f64> =
            tree.iter().map(|&c| ((c, None), 0.0)).collect();
        let mut back = HashMap::new();
        while let Some(Step {
            cost, cell, way, ..
        }) = heap.pop()
        {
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
            let crossing = way.is_some() && self.lines_at(cell).iter().any(|n| n.net != net);
            for d in WAYS.map(Way::step) {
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
                let mut others = self.lines_at(new).iter().filter(|n| n.net != net);
                if let Some(&Crossing { ways, .. }) = others.next() {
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
                    if (self.lines_at(beside).iter()).any(|n| n.net != net && n.ways & along != 0) {
                        price += 0.6;
                    }
                }
                let total = cost + price;
                if total < *best.get(&(new, Some(d))).unwrap_or(&1e9) {
                    best.insert((new, Some(d)), total);
                    back.insert((new, Some(d)), (cell, way));
                    heap.push(Step {
                        total: total + guess(new),
                        cost: total,
                        cell: new,
                        way: Some(d),
                    });
                }
            }
        }
        None
    }

    // ------------------------------------------------------------ writing

    fn write(&self, path: &Path) -> Done {
        let mut ids = Ids(self.name.id(), 0);
        let root = ids.id();
        let project = path.file_stem().unwrap_or_default().to_string_lossy();
        let (mut libs, mut out) = (vec![], vec![]);
        let font = "(effects (font (size 1 1))";
        for Drawn { reference, units } in &self.parts {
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
                for Pin {
                    numbers: n,
                    x: px,
                    y: py,
                    way,
                } in &unit.pins
                {
                    let angle = match way {
                        Way::Right => 180,
                        Way::Left => 0,
                        Way::Up => 270,
                        Way::Down => 90,
                    };
                    let kind = self.types.get(reference).and_then(|t| t.get(n));
                    let names = self.names.iter().find(|p| p.reference == *reference);
                    let name = names.and_then(|p| p.pins.iter().find(|p| p.number == *n));
                    let (Some(kind), Some(PinName { name, .. })) = (kind, name) else {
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
                    &value(reference, written)?,
                    (unit.x, unit.y),
                    unit.label,
                    &unit.lines,
                );
                let pins: Vec<&str> = unit.pins.iter().map(|p| p.numbers.as_str()).collect();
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
        for (i, flag) in self.power.iter().enumerate() {
            let Flag { net, way, pen, .. } = flag;
            let (x, y) = flag.cell;
            let shape = format!("{net}_{}", way.letter()).replace('/', "_");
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
            let place = format!("{} {}", mm(f64::from(x)), mm(f64::from(y)));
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
                flag.cell,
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
        for lead in &self.leads {
            *ends.entry(lead.cell).or_default() += 1;
        }
        for cells in &self.wires {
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
            "(kicad_sch (version 20231120) (generator \"retro\") (uuid \"{root}\") (paper \"{:?}\") (title_block (title {}))\n(lib_symbols\n{})\n{}\n(sheet_instances (path \"/\" (page \"1\"))))\n",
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
        let same = |nets: &[Net]| -> BTreeSet<BTreeSet<PinId>> {
            nets.iter().map(|n| n.pins.clone()).collect()
        };
        let (ours, theirs) = (same(&netlist(path)?), same(&self.source));
        for (word, a, b) in [
            ("only in the source", &theirs, &ours),
            ("only in the drawing", &ours, &theirs),
        ] {
            for pins in a.difference(b) {
                let pins: Vec<_> = pins
                    .iter()
                    .map(|p| format!("{}.{}", p.reference, p.number))
                    .collect();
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
        for Pins { reference, pins } in &self.names {
            let drawn = self.parts.iter().find(|p| p.reference == *reference);
            for PinName { number: n, .. } in pins {
                let drawn = drawn.is_some_and(|d| {
                    d.units
                        .iter()
                        .any(|u| u.pins.iter().any(|p| p.numbers == *n))
                });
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
    let (mut hide, mut just) = (["(hide yes)"; 2], "");
    if let Some(label) = label.filter(|_| !rows.is_empty()) {
        just = label.align.justify();
        spot = [0.0, 1.0, 2.0].map(|i| (x + label.x, y + label.y + i * LINE));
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
fn draw_one(name: Name, out: &Path, theme: &str, log: &mut String) -> Result<bool, Error> {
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
    let many = first.parts.into_iter().filter(|p| p.units.len() > 1);
    let mut s = build(&many.map(|p| p.reference).collect())?;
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
    let names: Vec<Name> = if names.is_empty() {
        retro_sheets::NAMES.to_vec()
    } else {
        names.iter().map(|n| n.parse()).collect::<Result<_, _>>()?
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
        Err(format!(
            "not good: {}",
            bad.iter()
                .map(|n: &Name| n.id())
                .collect::<Vec<_>>()
                .join(" ")
        )
        .into())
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
            assert_eq!(value(reference, text).unwrap(), shown, "{reference} {text}");
        }
    }

    #[test]
    fn a_line_goes_around_a_body() {
        let mut s = Sheet {
            w: 40,
            h: 40,
            ..Sheet::empty(Name::Lid, Paper::A4)
        };
        for cell in [(5, 10), (25, 10)] {
            s.leads.push(Lead {
                net: "N".into(),
                cell,
            });
        }
        s.block([12.0, 5.0, 18.0, 15.0], "U1");
        s.route().expect("a way");
        let cells = &s.wires[0];
        assert!(cells.iter().any(|c| c.0 == (25, 10)));
        assert!(cells.iter().all(|c| !s.hard.contains_key(&c.0)));
    }
}
