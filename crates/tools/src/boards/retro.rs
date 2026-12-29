//! Draws the schematics again the way a television set of the fifties had them: one sheet, the signal from left to right, real lines instead of net names.
//!
//! Only the places of the parts stand in `retro_sheets`. Parts, values and connections come from the KiCad projects, which stay the source and are never written.
//! The lines find their way by themselves. A sheet is only written after KiCad reads the same connections from it as from its source.

use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use geo::Coord;
use indexmap::IndexMap;
use regex_lite::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::kicad::{self, Name, Node, PinName, Pins, Size};
use super::retro_sheets;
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
    /// In mm.
    fn size(self) -> Size {
        let (width, height) = match self {
            Self::A4 => (297.0, 210.0),
            Self::A3 => (420.0, 297.0),
            Self::A2 => (594.0, 420.0),
            Self::A1 => (841.0, 594.0),
        };
        Size { width, height }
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
            Self::Right => cell(1, 0),
            Self::Left => cell(-1, 0),
            Self::Down => cell(0, 1),
            Self::Up => cell(0, -1),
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

/// A crossing of the grid, or a step from one to the next.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cell {
    pub x: i32,
    pub y: i32,
}

impl std::fmt::Debug for Cell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

pub const fn cell(x: i32, y: i32) -> Cell {
    Cell { x, y }
}

/// A place in a symbol or on the sheet.
pub const fn xy(x: f64, y: f64) -> Coord {
    Coord { x, y }
}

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
        for (to, from) in b.iter_mut().zip(hash) {
            *to = from;
        }
        b[6] = b[6] & 0x0f | 0x40;
        b[8] = b[8] & 0x3f | 0x80;
        let hex = format!("{:032x}", u128::from_be_bytes(b));
        let (first, rest) = hex.split_at(8);
        let (second, rest) = rest.split_at(4);
        let (third, rest) = rest.split_at(4);
        let (fourth, fifth) = rest.split_at(4);
        format!("{first}-{second}-{third}-{fourth}-{fifth}")
    }
}

// ---------------------------------------------------------------- lines

/// How a line or what it encloses is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Solid,
    Dashed,
    Filled,
}

/// How letters are drawn.
#[derive(Clone, Copy)]
pub struct Font {
    pub size: f64,
    pub align: Align,
    /// The letters are turned to read upwards.
    pub up: bool,
}

pub const fn font(size: f64, align: Align) -> Font {
    Font {
        size,
        align,
        up: false,
    }
}

impl Font {
    pub const fn turned(self) -> Self {
        Self { up: true, ..self }
    }
}

enum Item {
    Line {
        points: Vec<Coord>,
        width: f64,
        style: Style,
    },
    Ring {
        middle: Coord,
        radius: f64,
        width: f64,
        fill: bool,
    },
    Bow {
        points: [Coord; 3],
        width: f64,
    },
    Text {
        place: Coord,
        text: String,
        font: Font,
        bold: bool,
    },
}

/// Lines of a symbol, or of the sheet. Places from its middle, y down.
#[derive(Default)]
pub struct Pen(Vec<Item>);

impl Pen {
    pub fn styled(&mut self, points: &[Coord], width: f64, style: Style) {
        self.0.push(Item::Line {
            points: points.to_vec(),
            width,
            style,
        });
    }

    pub fn line(&mut self, points: &[Coord]) {
        self.styled(points, 0.25, Style::Solid);
    }

    pub fn wide(&mut self, points: &[Coord], width: f64) {
        self.styled(points, width, Style::Solid);
    }

    pub fn rect(&mut self, [x0, y0, x1, y1]: [f64; 4], width: f64, style: Style) {
        let points = [xy(x0, y0), xy(x1, y0), xy(x1, y1), xy(x0, y1), xy(x0, y0)];
        self.styled(&points, width, style);
    }

    pub fn ring(&mut self, x: f64, y: f64, r: f64) {
        self.circle(x, y, r, 0.25);
    }

    pub fn dot(&mut self, x: f64, y: f64, r: f64) {
        self.0.push(Item::Ring {
            middle: xy(x, y),
            radius: r,
            width: 0.25,
            fill: true,
        });
    }

    pub fn circle(&mut self, x: f64, y: f64, r: f64, width: f64) {
        self.0.push(Item::Ring {
            middle: xy(x, y),
            radius: r,
            width,
            fill: false,
        });
    }

    pub fn bow(&mut self, points: [Coord; 3], width: f64) {
        self.0.push(Item::Bow { points, width });
    }

    pub fn text(&mut self, place: Coord, text: &str, font: Font) {
        self.0.push(Item::Text {
            place,
            text: text.into(),
            font,
            bold: false,
        });
    }

    pub fn bold_text(&mut self, place: Coord, text: &str, font: Font) {
        self.0.push(Item::Text {
            place,
            text: text.into(),
            font,
            bold: true,
        });
    }

    /// Solid tip, pointing along `towards`.
    pub fn arrow(&mut self, tip: Coord, towards: Coord, s: f64) {
        let (x, y) = (tip.x, tip.y);
        let n = towards.x.hypot(towards.y);
        let (dx, dy) = (towards.x / n * s, towards.y / n * s);
        let points = [
            tip,
            xy(x - dx * 1.5 - dy * 0.6, y - dy * 1.5 + dx * 0.6),
            xy(x - dx * 1.5 + dy * 0.6, y - dy * 1.5 - dx * 0.6),
            tip,
        ];
        self.styled(&points, 0.1, Style::Filled);
    }

    /// From x, y on to the right or down.
    pub fn coil(&mut self, x: f64, y: f64, turns: u32, up: bool) {
        let r = 0.4;
        for i in 0..turns {
            let a = 2.0 * r * f64::from(i);
            let place = |u: f64, v: f64| {
                if up {
                    xy(x + v, y + u)
                } else {
                    xy(x + u, y - v)
                }
            };
            let points = [place(a, 0.0), place(a + r, r), place(a + 2.0 * r, 0.0)];
            self.bow(points, 0.25);
        }
    }

    /// k = -1 in symbols, where y goes up. Only lines of the sheet have ids.
    fn write(&self, k: f64, mut ids: Option<&mut Ids>) -> String {
        let at = |p: Coord| format!("{} {}", mm(p.x), mm(k * p.y));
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
                style,
            } => {
                let points: Vec<_> = points.iter().map(|&p| format!("(xy {})", at(p))).collect();
                format!(
                    "(polyline (pts {}) {} (fill (type {})) {})",
                    points.join(" "),
                    stroke(*w, *style == Style::Dashed),
                    filled(*style == Style::Filled),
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
                font: Font { size, align, up },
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
    at: Cell,
    pen: Pen,
    pins: Vec<Pin>,
    label: Option<Label>,
    lines: Vec<String>,
}

/// One drawing of a part, or of one of its pieces.
pub struct Symbol<'a> {
    pub pen: Pen,
    pub pins: &'a [Pin],
    /// Box from the middle.
    pub body: [f64; 4],
    pub label: Option<Label>,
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

/// A cell of a line and where it goes on from there, as `bit`.
#[derive(Clone, Copy)]
struct Branch {
    cell: Cell,
    ways: u8,
}

type Wire = Vec<Branch>;

/// Letters or a body that nothing else may cover.
struct Covered {
    area: [f64; 4],
    text: String,
}

pub struct Sheet {
    name: Name,
    paper: Paper,
    w: i32,
    h: i32,
    title: String,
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
    decor: Pen,
    hard: HashMap<Cell, String>,
    own: HashMap<Cell, String>,
    soft: HashMap<Cell, f64>,
    boxes: Vec<Covered>,
    /// The lines of all nets through each cell, in the order of the first line.
    used: IndexMap<Cell, Vec<Crossing>>,
    log: Vec<String>,
    /// The first thing that makes the drawing impossible.
    fault: Option<String>,
}

/// The cells that the line of one net has to reach.
struct Run<'a> {
    net: &'a str,
    cells: Vec<Cell>,
}

/// The nets with more than one lead, the shortest first.
fn runs(leads: &[Lead]) -> Vec<Run<'_>> {
    let mut nets: IndexMap<&str, Vec<Cell>> = IndexMap::new();
    for Lead { net, cell } in leads {
        let cells = nets.entry(net).or_default();
        if !cells.contains(cell) {
            cells.push(*cell);
        }
    }
    let nets = nets.into_iter().map(|(net, cells)| Run { net, cells });
    let mut nets: Vec<Run> = nets.collect();
    nets.retain(|n| n.cells.len() > 1);
    nets.sort_by_cached_key(|Run { net, cells }| {
        let width = |f: fn(&Cell) -> i32| {
            cells.iter().map(f).max().unwrap_or(0) - cells.iter().map(f).min().unwrap_or(0)
        };
        (width(|c| c.x) + width(|c| c.y), (*net).to_owned())
    });
    nets
}

fn bit(d: Cell) -> u8 {
    match (d.x, d.y) {
        (1, 0) => 1,
        (-1, 0) => 2,
        (0, 1) => 4,
        _ => 8,
    }
}

/// Where the router is and the direction it got there in.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct State {
    cell: Cell,
    way: Option<Cell>,
}

/// Smallest first.
struct Step {
    /// With the guess for the rest of the way.
    total: f64,
    cost: f64,
    state: State,
}

impl Ord for Step {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (o.total.total_cmp(&self.total))
            .then_with(|| o.cost.total_cmp(&self.cost))
            .then_with(|| {
                let (a, b) = (o.state, self.state);
                (a.cell, a.way).cmp(&(b.cell, b.way))
            })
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
    (a.x - b.x).abs() + (a.y - b.y).abs()
}

impl Sheet {
    fn empty(name: Name, paper: Paper) -> Self {
        let Size { width, height } = paper.size();
        Self {
            name,
            paper,
            w: (width / U) as i32,
            h: (height / U) as i32,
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
            used: IndexMap::new(),
            log: vec![],
            fault: None,
        }
    }

    pub fn new(
        name: Name,
        paper: Paper,
        flags: &[&'static str],
        many: &HashSet<String>,
    ) -> Result<Self, Error> {
        let source = kicad::projects().join(format!("desk-{name}.kicad_sch"));
        let tree = Node::read(&source)?;
        let mut s = Self {
            title: tree.first("title_block")?.first("title")?.at(1).into(),
            names: kicad::pin_names(&tree)?,
            flags: [&["GND"], flags].concat(),
            many: many.clone(),
            ..Self::empty(name, paper)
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

    fn fail(&mut self, why: String) {
        self.fault.get_or_insert(why);
    }

    fn warn(&mut self, what: &str) {
        self.log.push(format!("  {}: {what}", self.name));
    }

    /// Frames and pictures that belong to no part.
    pub fn decor(&mut self) -> &mut Pen {
        &mut self.decor
    }

    /// The diagram number under each sheet.
    pub fn caption(&mut self) {
        let number = match self.name {
            Name::Main => 1,
            Name::Lever => 2,
            Name::Panel => 3,
            Name::Knobs => 4,
            Name::Lid => 5,
        };
        let text = format!("Diagram {number}. DragonBridge. {}", self.title);
        let at = xy(f64::from(self.w - 6), f64::from(self.h - 5));
        let font = font(3.0, Align::Right);
        self.decor.bold_text(at, &text, font);
        self.words(at, &text, font);
    }

    pub fn net_of(&mut self, reference: &str, number: &str) -> String {
        if let Some(net) = self.net.get(&pin_id(reference, number)) {
            net.clone()
        } else {
            self.fail(format!("{reference}: pin {number} is in no net"));
            String::new()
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
        if let Some(p) = self.names.iter().find(|p| p.reference == reference) {
            p.pins.clone()
        } else {
            self.fail(format!("no part {reference}"));
            vec![]
        }
    }

    pub fn name_of(&mut self, reference: &str, number: &str) -> String {
        if let Some(p) = self
            .pin_list(reference)
            .into_iter()
            .find(|p| p.number == number)
        {
            p.name
        } else {
            self.fail(format!("{reference}: no pin {number}"));
            String::new()
        }
    }

    /// The number of the pin with that name.
    pub fn number_of(&mut self, reference: &str, name: &str) -> String {
        let pins = self.pin_list(reference);
        if let Some(p) = pins.into_iter().rev().find(|p| p.name == name) {
            p.number
        } else {
            self.fail(format!("{reference}: no pin {name}"));
            String::new()
        }
    }

    /// The first pin that is not this one.
    pub fn other(&mut self, reference: &str, number: &str) -> String {
        let pins = self.pin_list(reference);
        if let Some(p) = pins.into_iter().find(|p| p.number != number) {
            p.number
        } else {
            self.fail(format!("{reference}: no second pin"));
            String::new()
        }
    }

    pub fn is_flag(&self, net: &str) -> bool {
        self.flags.contains(&net)
    }

    pub fn value_of(&mut self, reference: &str) -> String {
        if let Some(v) = self.values.get(reference) {
            v.clone()
        } else {
            self.fail(format!("no part {reference}"));
            String::new()
        }
    }

    /// A body: no line inside, and no second body.
    pub fn block(&mut self, [x0, y0, x1, y1]: [f64; 4], what: &str) {
        for x in x0.ceil() as i32..=x1.floor() as i32 {
            for y in y0.ceil() as i32..=y1.floor() as i32 {
                let there = self.hard.entry(cell(x, y)).or_insert_with(|| what.into());
                if there != what {
                    let there = there.clone();
                    self.warn(&format!("{what} lies on {there} at {x}, {y}"));
                }
            }
        }
    }

    /// Keeps lines away from the letters.
    pub fn words(&mut self, at: Coord, text: &str, Font { size, align, .. }: Font) {
        let (x, y) = (at.x, at.y);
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
            self.warn(&clash);
        }
        self.boxes.push(Covered {
            area,
            text: text.into(),
        });
        for cx in (area[0] - 0.1).floor() as i32 + 1..(area[2] + 0.1).ceil() as i32 {
            for cy in (area[1] - 0.2).floor() as i32 + 1..(area[3] + 0.2).ceil() as i32 {
                self.soft.insert(cell(cx, cy), 14.0);
            }
        }
    }

    pub fn unit(&mut self, reference: &str, at: Cell, symbol: Symbol, show: bool) {
        let Symbol {
            pen,
            pins,
            body,
            label,
        } = symbol;
        let drawn = self.parts.iter().find(|p| p.reference == reference);
        let first = drawn.map_or(0, |p| p.units.len());
        let written = self.connect(reference, at, pins);
        let (fx, fy) = (f64::from(at.x), f64::from(at.y));
        self.block(
            [fx + body[0], fy + body[1], fx + body[2], fy + body[3]],
            reference,
        );
        for pin in pins {
            self.guard_lead(reference, at, pin, body);
        }
        let mut lines = vec![];
        if let Some(spot) = label {
            lines = self.label_lines(reference, first, spot, show);
            for (i, s) in lines.iter().enumerate() {
                let y = fy + spot.y + i as f64 * LINE;
                self.words(xy(fx + spot.x, y), s, font(TEXT, spot.align));
            }
        }
        let unit = Unit {
            at,
            pen,
            pins: written,
            label,
            lines,
        };
        match self.parts.iter_mut().find(|p| p.reference == reference) {
            Some(part) => part.units.push(unit),
            None => self.parts.push(Drawn {
                reference: reference.into(),
                units: vec![unit],
            }),
        }
    }

    /// Puts every pin on its net and gives them back one by one.
    fn connect(&mut self, reference: &str, at: Cell, pins: &[Pin]) -> Vec<Pin> {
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
            let end = cell(at.x + px, at.y + py);
            let first = numbers.first().copied().unwrap_or_default();
            self.pin(&pin_id(reference, first), net, end, *way);
            written.extend(numbers.iter().map(|n| pin(n, *px, *py, *way)));
        }
        written
    }

    /// No line across the leads either.
    fn guard_lead(&mut self, reference: &str, at: Cell, lead: &Pin, body: [f64; 4]) {
        let step = lead.way.step();
        let (mut cx, mut cy) = (lead.x - step.x, lead.y - step.y);
        loop {
            let (u, v) = (f64::from(cx), f64::from(cy));
            let near =
                body[0] - 6.0 < u && u < body[2] + 6.0 && body[1] - 6.0 < v && v < body[3] + 6.0;
            let inside = body[0] <= u && u <= body[2] && body[1] <= v && v <= body[3];
            if !near || inside {
                break;
            }
            self.hard
                .entry(cell(at.x + cx, at.y + cy))
                .or_insert_with(|| reference.into());
            (cx, cy) = (cx - step.x, cy - step.y);
        }
    }

    /// Reference and value as they stand beside piece number `first` of a part.
    fn label_lines(
        &mut self,
        reference: &str,
        first: usize,
        spot: Label,
        show: bool,
    ) -> Vec<String> {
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
        let cut = text.char_indices().find_map(|(i, c)| {
            let (value, rest) = text.split_at(i + c.len_utf8());
            let rest = rest.strip_prefix(' ')?;
            "ΩFH".contains(c).then_some((value, rest))
        });
        let mut lines = match cut {
            Some((value, rest)) if spot.align != Align::Middle => {
                vec![shown, value.into(), rest.into()]
            }
            _ => vec![shown, text.clone()],
        };
        lines.retain(|s| !s.is_empty());
        if spot.one_line {
            lines = vec![lines.join("  ")];
        }
        lines
    }

    fn pin(&mut self, id: &PinId, net: String, end: Cell, way: Way) {
        let PinId { reference, number } = id;
        let at = format!("{end:?}");
        if let Some(other) = self.own.get(&end).filter(|o| **o != net) {
            let what = format!("pin {reference}.{number} touches {other} at {at}");
            self.warn(&what);
        }
        if let Some(body) = self.hard.get(&end) {
            let what = format!("pin {reference}.{number} ends in {body} at {at}");
            self.warn(&what);
        }
        self.own.insert(end, net.clone());
        if self.alone.contains(id) {
            self.nc.push(end);
        } else if self.is_flag(&net) {
            self.flag(net, end, way);
        } else {
            let step = way.step();
            self.own
                .entry(cell(end.x + step.x, end.y + step.y))
                .or_insert_with(|| net.clone());
            self.leads.push(Lead { net, cell: end });
        }
    }

    /// The end of a lead: the chassis, or a terminal with the name of the supply.
    fn flag(&mut self, net: String, end: Cell, way: Way) {
        if self.power.iter().any(|p| p.net == net && p.cell == end) {
            return;
        }
        let Cell { x, y } = end;
        let (mut pen, Cell { x: dx, y: dy }) = (Pen::default(), way.step());
        let (fx, fy) = (f64::from(dx), f64::from(dy));
        if net == "GND" {
            if way == Way::Up {
                self.fail(format!("{}: ground points up at {x}, {y}", self.name));
            }
            if dx != 0 {
                pen.line(&[xy(0.0, 0.0), xy(fx * 0.6, 0.0), xy(fx * 0.6, 0.6)]);
            } else {
                pen.line(&[xy(0.0, 0.0), xy(0.0, 0.6)]);
            }
            pen.wide(&[xy(fx * 0.6 - 0.55, 0.6), xy(fx * 0.6 + 0.55, 0.6)], 0.7);
        } else {
            pen.line(&[xy(0.0, 0.0), xy(fx * 0.7, fy * 0.7)]);
            pen.ring(fx * 0.9, fy * 0.9, 0.2);
            let (u, v, to) = match way {
                Way::Right => (fx * 1.35, 0.0, Align::Left),
                Way::Left => (fx * 1.35, 0.0, Align::Right),
                Way::Down | Way::Up => (0.0, fy * 1.6, Align::Middle),
            };
            pen.text(xy(u, v), &net, font(TEXT, to));
            let place = xy(f64::from(x) + u, f64::from(y) + v);
            self.words(place, &net, font(TEXT, to));
        }
        self.hard
            .entry(cell(x + dx, y + dy))
            .or_insert_with(|| net.clone());
        self.power.push(Flag {
            net,
            cell: end,
            way,
            pen,
        });
    }

    pub fn note(&mut self, at: Coord, text: &str, font: Font) {
        self.decor.text(at, text, font);
        self.words(at, text, font);
    }

    /// A note in the usual size.
    pub fn head(&mut self, x: i32, y: i32, text: &str) {
        let at = xy(f64::from(x), f64::from(y));
        self.note(at, text, font(2.0, Align::Left));
    }

    // ------------------------------------------------------------ routing

    fn cell_mut(&mut self, cell: Cell) -> &mut Vec<Crossing> {
        self.used.entry(cell).or_default()
    }

    fn lines_at(&self, cell: Cell) -> &[Crossing] {
        self.used.get(&cell).map_or(&[], Vec::as_slice)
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
        let leads = std::mem::take(&mut self.leads);
        let routed = self.draw_nets(&runs(&leads));
        self.leads = leads;
        routed?;
        let mut wires: IndexMap<&String, Wire> = IndexMap::new();
        for (cell, crossings) in &self.used {
            for Crossing { net, ways } in crossings {
                wires.entry(net).or_default().push(Branch {
                    cell: *cell,
                    ways: *ways,
                });
            }
        }
        self.wires = wires.into_values().collect();
        Ok(())
    }

    fn draw_nets(&mut self, nets: &[Run]) -> Done {
        // later passes draw each line again, now that all others are known
        for _ in 0..3 {
            for Run { net, cells } in nets {
                for crossings in self.used.values_mut() {
                    crossings.retain(|n| n.net != *net);
                }
                let [first, rest @ ..] = cells.as_slice() else {
                    continue;
                };
                let mut tree = HashSet::from([*first]);
                let mut rest = rest.to_vec();
                let nearest = |rest: &[Cell], tree: &HashSet<Cell>| {
                    let way = |c: Cell| tree.iter().map(|&t| far(c, t)).min().unwrap_or(0);
                    let all = rest.iter().enumerate();
                    all.min_by_key(|(_, c)| way(**c)).map(|(i, _)| i)
                };
                while let Some(i) = nearest(&rest, &tree) {
                    let goal = rest.remove(i);
                    if tree.contains(&goal) {
                        continue;
                    }
                    let path = self
                        .path(net, &tree, goal)
                        .ok_or_else(|| format!("{}: no way for {net} to {goal:?}", self.name))?;
                    for [a, b] in path.array_windows().copied() {
                        self.join(net, a, cell(b.x - a.x, b.y - a.y));
                        self.join(net, b, cell(a.x - b.x, a.y - b.y));
                    }
                    tree.extend(path);
                }
            }
        }
        Ok(())
    }

    fn path(&self, net: &str, tree: &HashSet<Cell>, goal: Cell) -> Option<Vec<Cell>> {
        let guess = |c: Cell| f64::from(far(c, goal));
        let start = |cell| State { cell, way: None };
        let mut heap: BinaryHeap<Step> = tree
            .iter()
            .map(|&cell| Step {
                total: guess(cell),
                cost: 0.0,
                state: start(cell),
            })
            .collect();
        let mut best: HashMap<State, f64> = tree.iter().map(|&c| (start(c), 0.0)).collect();
        let mut back: HashMap<State, State> = HashMap::new();
        while let Some(Step { cost, state, .. }) = heap.pop() {
            if best.get(&state).is_some_and(|known| *known < cost) {
                continue;
            }
            let State { cell: from, way } = state;
            if from == goal {
                let (mut out, mut state) = (vec![from], state);
                while let Some(&before) = back.get(&state) {
                    state = before;
                    out.push(state.cell);
                }
                out.reverse();
                return Some(out);
            }
            let crossing = way.is_some() && self.lines_at(from).iter().any(|n| n.net != net);
            for d in WAYS.map(Way::step) {
                if way.is_some_and(|w| d == cell(-w.x, -w.y) || crossing && d != w) {
                    continue;
                }
                let new = cell(from.x + d.x, from.y + d.y);
                let Some(price) = self.price(net, new, d, goal) else {
                    continue;
                };
                let turn = if way.is_some_and(|w| d != w) {
                    2.5
                } else {
                    0.0
                };
                let total = cost + price + turn;
                let next = State {
                    cell: new,
                    way: Some(d),
                };
                if total < *best.get(&next).unwrap_or(&1e9) {
                    best.insert(next, total);
                    back.insert(next, state);
                    heap.push(Step {
                        total: total + guess(new),
                        cost: total,
                        state: next,
                    });
                }
            }
        }
        None
    }

    /// What it costs to step onto a cell, going `d`. None: the net may not go there.
    fn price(&self, net: &str, new: Cell, d: Cell, goal: Cell) -> Option<f64> {
        if !(1..self.w - 1).contains(&new.x)
            || !(1..self.h - 1).contains(&new.y)
            || self.hard.contains_key(&new)
            || self.own.get(&new).is_some_and(|o| o != net)
        {
            return None;
        }
        let mut price = 1.0 + self.soft.get(&new).unwrap_or(&0.0);
        let along = bit(d) | bit(cell(-d.x, -d.y));
        let mut others = self.lines_at(new).iter().filter(|n| n.net != net);
        if let Some(&Crossing { ways, .. }) = others.next() {
            // only straight across another line, never along it or onto its corner
            let straight = ways == 3 || ways == 12;
            if others.next().is_some() || !straight || ways & along != 0 || new == goal {
                return None;
            }
            price += 3.0;
        }
        for s in [1, -1] {
            // room between lines that run side by side
            let beside = cell(new.x + d.y * s, new.y + d.x * s);
            if (self.lines_at(beside).iter()).any(|n| n.net != net && n.ways & along != 0) {
                price += 0.6;
            }
        }
        Some(price)
    }

    // ------------------------------------------------------------ writing

    fn write(&self, path: &Path) -> Done {
        let mut ids = Ids(self.name.id(), 0);
        let root = ids.id();
        let project = path.file_stem().unwrap_or_default().to_string_lossy();
        let sheet = SheetId {
            root: &root,
            project: &project,
        };
        let (mut libs, mut out) = (vec![], vec![]);
        self.write_parts(&sheet, &mut ids, &mut libs, &mut out)?;
        self.write_flags(&sheet, &mut ids, &mut libs, &mut out);
        self.write_lines(&mut ids, &mut out);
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

    /// The symbol of every part, and its pieces on the sheet.
    fn write_parts(
        &self,
        sheet: &SheetId,
        ids: &mut Ids,
        libs: &mut Vec<String>,
        out: &mut Vec<String>,
    ) -> Done {
        for part in &self.parts {
            libs.push(self.symbol(part)?);
            let Drawn { reference, units } = part;
            let Some(written) = self.values.get(reference) else {
                return Err(format!("no part {reference}").into());
            };
            for (i, unit) in units.iter().enumerate() {
                let props = props(
                    reference,
                    &value(reference, written)?,
                    unit.at,
                    unit.label,
                    &unit.lines,
                );
                let pins: Vec<&str> = unit.pins.iter().map(|p| p.numbers.as_str()).collect();
                let item = Instance {
                    lib: &format!("retro:{reference}"),
                    reference,
                    unit: i + 1,
                    at: unit.at,
                    props: &props,
                    pins: &pins,
                };
                out.push(instance(ids, sheet, &item));
            }
        }
        Ok(())
    }

    fn symbol(&self, Drawn { reference, units }: &Drawn) -> Result<String, Error> {
        let font = "(effects (font (size 1 1))";
        let mut text = vec![format!(
            "(symbol \"retro:{reference}\" (pin_numbers (hide yes)) (pin_names (offset 0) (hide yes)) (exclude_from_sim no) (in_bom yes) (on_board yes)\n{}",
            props(reference, "", cell(0, 0), None, &[])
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
        Ok(text.join("\n") + ")")
    }

    /// The chassis and the terminals of the supplies.
    fn write_flags(
        &self,
        sheet: &SheetId,
        ids: &mut Ids,
        libs: &mut Vec<String>,
        out: &mut Vec<String>,
    ) {
        let font = "(effects (font (size 1 1))";
        let mut shapes = HashSet::new();
        for (i, flag) in self.power.iter().enumerate() {
            let Flag { net, way, pen, .. } = flag;
            let Cell { x, y } = flag.cell;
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
            let item = Instance {
                lib: &format!("retro:{shape}"),
                reference: &reference,
                unit: 1,
                at: flag.cell,
                props: &hidden,
                pins: &["1"],
            };
            out.push(instance(ids, sheet, &item));
        }
    }

    /// The crosses, the junctions and the wires between them.
    fn write_lines(&self, ids: &mut Ids, out: &mut Vec<String>) {
        let place = |c: Cell| format!("{} {}", mm(f64::from(c.x)), mm(f64::from(c.y)));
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
        for wire in &self.wires {
            let ways_of: HashMap<Cell, u8> = wire.iter().map(|b| (b.cell, b.ways)).collect();
            for &Branch { cell: from, ways } in wire {
                let lines = ways.count_ones();
                let straight = (ways == 3 || ways == 12) && !ends.contains_key(&from);
                if lines + ends.get(&from).unwrap_or(&0) > 2 {
                    out.push(format!(
                        "(junction (at {}) (diameter 1.1) (color 0 0 0 0) (uuid \"{}\"))",
                        place(from),
                        ids.id()
                    ));
                }
                if straight {
                    continue;
                }
                // Right before down: the order in which Python walks this set.
                for d in [cell(1, 0), cell(0, 1)] {
                    if ways & bit(d) == 0 {
                        continue;
                    }
                    let end = run_end(from, d, &ways_of, &ends);
                    out.push(format!(
                        "(wire (pts (xy {}) (xy {})) (stroke (width 0) (type default)) (uuid \"{}\"))",
                        place(from),
                        place(end),
                        ids.id()
                    ));
                }
            }
        }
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
                let line = format!("  {}, {word}: {}", self.name, pins.join(" "));
                self.log.push(line);
            }
        }
        let faults = self.erc(path)?;
        Ok(ours == theirs && faults == 0)
    }

    /// Writes down what ERC finds and counts it.
    fn erc(&mut self, path: &Path) -> Result<usize, Error> {
        let report = path.with_extension("json");
        kicad::cli(&[&"sch", &"erc", &"--format", &"json", &"-o", &report, &path])?;
        let erc: Value = serde_json::from_str(&std::fs::read_to_string(&report)?)?;
        std::fs::remove_file(&report)?;
        let mut faults = 0;
        let sheets = erc
            .get("sheets")
            .and_then(Value::as_array)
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
            self.log.push(format!(
                "  {}, ERC: {}: {} {}",
                self.name,
                word(&v["type"]),
                word(&v["description"]),
                items.join("; ")
            ));
        }
        Ok(faults)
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
    Cell { x, y }: Cell,
    label: Option<Label>,
    rows: &[String],
) -> String {
    let (x, y) = (f64::from(x), f64::from(y));
    let mut spot = [xy(x, y); 3];
    let (mut hide, mut just) = (["(hide yes)"; 2], "");
    if let Some(label) = label.filter(|_| !rows.is_empty()) {
        just = label.align.justify();
        spot = [0.0, 1.0, 2.0].map(|i| xy(x + label.x, y + label.y + i * LINE));
        hide = ["", "(hide yes)"];
    }
    let prop = |name: &str, val: &str, at: Coord, hidden: &str| {
        format!(
            "(property {} {} (at {} {} 0) (effects (font (size {TEXT} {TEXT}) (thickness {:.3}) (italic yes)){just} {hidden}))",
            q(name),
            q(val),
            mm(at.x),
            mm(at.y),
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

/// Where a line that leaves `from` going `d` has its other end: at a lead, a corner or a branch.
fn run_end(from: Cell, d: Cell, ways: &HashMap<Cell, u8>, ends: &HashMap<Cell, u32>) -> Cell {
    let through = bit(d) | bit(cell(-d.x, -d.y));
    let mut end = from;
    loop {
        end = cell(end.x + d.x, end.y + d.y);
        if ways.get(&end) != Some(&through) || ends.contains_key(&end) {
            return end;
        }
    }
}

/// The names under which KiCad knows a sheet.
struct SheetId<'a> {
    root: &'a str,
    project: &'a str,
}

/// A symbol as it stands on a sheet.
struct Instance<'a> {
    lib: &'a str,
    reference: &'a str,
    unit: usize,
    at: Cell,
    props: &'a str,
    pins: &'a [&'a str],
}

fn instance(ids: &mut Ids, sheet: &SheetId, item: &Instance) -> String {
    let &Instance {
        unit,
        at: Cell { x, y },
        props,
        ..
    } = item;
    let mut out = format!(
        "(symbol (lib_id {}) (at {} {} 0) (unit {unit}) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (uuid \"{}\") {props}",
        q(item.lib),
        mm(f64::from(x)),
        mm(f64::from(y)),
        ids.id()
    );
    out.extend(
        item.pins
            .iter()
            .map(|n| format!("(pin {} (uuid \"{}\"))", q(n), ids.id())),
    );
    out + &format!(
        "(instances (project {} (path \"/{}\" (reference {}) (unit {unit})))))",
        q(sheet.project),
        sheet.root,
        q(item.reference)
    )
}

// ---------------------------------------------------------------- the command

/// Draws one board and says whether it passed the checks.
fn draw_one(name: Name, out: &Path, theme: &str, log: &mut Vec<String>) -> Result<bool, Error> {
    let build = |many: &HashSet<String>| -> Result<Sheet, Error> {
        let mut s = retro_sheets::sheet(name, many)?;
        s.caption();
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
        log.append(&mut s.log);
        log.push(format!("  {name}: not drawn: {}", missing.join(" ")));
        return Ok(false);
    }
    let routed = s.route();
    log.append(&mut s.log);
    routed?;
    let dir = tempfile::tempdir_in(out)?;
    let new = dir.path().join(format!("desk-{name}.kicad_sch"));
    s.write(&new)?;
    let good = s.check(&new);
    log.append(&mut s.log);
    let good = good?;
    export_pdf(&new, dir.path(), theme)?;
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
    log.push(if good {
        format!("{name}: drawn, connections and ERC good")
    } else {
        let file = to.join(format!("desk-{name}.pdf"));
        format!("{name}: REFUSED, look at {}", file.display())
    });
    Ok(good)
}

/// The sheet as a PDF in the colours of the theme, beside it.
fn export_pdf(sheet: &Path, folder: &Path, theme: &str) -> Done {
    // KiCad looks for colour themes only in its own settings: give it private ones
    let config = folder.join("config");
    for version in ["", "11.0"] {
        let colors = config.join(version).join("colors");
        std::fs::create_dir_all(&colors)?;
        std::fs::write(colors.join("retro.json"), theme)?;
    }
    let pdf = sheet.with_extension("pdf");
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
            &sheet,
        ],
    )?;
    Ok(())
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
                    let mut log = vec![];
                    let good = draw_one(name, out, theme, &mut log).map_err(|e| e.to_string());
                    (log, good)
                })
            })
            .collect();
        threads
            .into_iter()
            .map(std::thread::ScopedJoinHandle::join)
            .collect()
    });
    let mut bad = vec![];
    for (name, result) in names.iter().zip(done) {
        // The panic itself is already printed.
        let Ok((log, good)) = result else {
            return Err(format!("{name}: the drawing crashed").into());
        };
        for line in log {
            println!("{line}");
        }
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
        for end in [cell(5, 10), cell(25, 10)] {
            s.leads.push(Lead {
                net: "N".into(),
                cell: end,
            });
        }
        s.block([12.0, 5.0, 18.0, 15.0], "U1");
        s.route().expect("a way");
        let cells = &s.wires[0];
        assert!(cells.iter().any(|c| c.cell == cell(25, 10)));
        assert!(cells.iter().all(|c| !s.hard.contains_key(&c.cell)));
    }
}
