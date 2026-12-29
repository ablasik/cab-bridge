//! The boards as the tools see them, read from the KiCad projects. KiCad is the source, nothing here writes to it.
//!
//! Millimetres, y up, seen from the front of each board.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::{Done, Error, root};

/// Where the upper left corner of each board lies in the coordinates of its module, which the housing and the desk model use.
const CORNER: [(&str, f64, f64); 5] = [
    ("panel", -65.0, 31.0),
    ("knobs", 40.2, 28.6),
    ("lid", -38.5, 8.0),
    ("main", -45.0, 107.5),
    ("lever", -40.0, 6.0),
];
/// Inner layers: the Gerber endings JLCPCB names for them.
const INNER: [(&str, &str); 2] = [("In1", "G2L"), ("In2", "G3L")];

pub struct Cable {
    pub name: &'static str,
    pub from: (&'static str, &'static str),
    /// The board and its plug. No plug: a bought part.
    pub to: (&'static str, Option<&'static str>),
    /// Colours from pin 1 on.
    pub wires: &'static str,
}

impl Cable {
    pub fn count(&self) -> usize {
        self.wires.split(' ').count()
    }
}

pub const CABLES: [Cable; 3] = [
    Cable {
        name: "panel",
        from: ("main", "J5"),
        to: ("panel", Some("J1")),
        wires: "red black orange black white black green black yellow",
    },
    Cable {
        name: "display",
        from: ("knobs", "J2"),
        to: ("display", None),
        wires: "red black yellow blue green orange white violet",
    },
    Cable {
        name: "lid",
        from: ("lever", "J3"),
        to: ("lid", Some("J1")),
        wires: "white yellow green blue orange violet black red",
    },
];

pub fn pcb() -> PathBuf {
    root().join("hardware/platform/pcb")
}

pub fn projects() -> PathBuf {
    pcb().join("kicad")
}

pub fn names() -> impl Iterator<Item = &'static str> {
    CORNER.iter().map(|c| c.0)
}

/// `main`, or `desk-main` as KiCad calls the project.
pub fn known(name: &str) -> Result<&'static str, Error> {
    let short = name.strip_prefix("desk-").unwrap_or(name);
    names()
        .find(|n| *n == short)
        .ok_or_else(|| format!("Unknown board: {name}").into())
}

/// Runs the command line of KiCad and gives back what it printed.
pub fn cli(args: &[&dyn AsRef<OsStr>]) -> Result<String, Error> {
    cli_with(None, args)
}

/// The same with a settings folder of its own for KiCad.
pub fn cli_with(settings: Option<&Path>, args: &[&dyn AsRef<OsStr>]) -> Result<String, Error> {
    let mac = "/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli";
    let program = std::env::var("KICAD_CLI").unwrap_or_else(|_| {
        let on_path = Command::new("kicad-cli").arg("version").output().is_ok();
        if on_path || !Path::new(mac).exists() {
            "kicad-cli".into()
        } else {
            mac.into()
        }
    });
    let out = Command::new(&program)
        .args(args)
        .envs(settings.map(|folder| ("KICAD_CONFIG_HOME", folder)))
        .output()
        .map_err(|e| format!("{program}: {e}. KICAD_CLI names another one"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() {
        let words: Vec<_> = args.iter().map(|a| a.as_ref().to_string_lossy()).collect();
        let errors = String::from_utf8_lossy(&out.stderr);
        return Err(format!("kicad-cli {}: {text}{errors}", words.join(" ")).into());
    }
    Ok(text)
}

// ---------------------------------------------------------------- the files of KiCad

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Word(String),
    List(Vec<Node>),
}

impl Node {
    pub fn read(path: &Path) -> Result<Node, Error> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Node::parse(&text).map_err(|e| format!("{}: {e}", path.display()).into())
    }

    pub fn parse(text: &str) -> Result<Node, Error> {
        let mut stack = vec![vec![]];
        let mut rest = text.trim_start();
        while let Some(c) = rest.chars().next() {
            let mut used = 1;
            match c {
                '(' => stack.push(vec![]),
                ')' => {
                    let done = stack.pop().ok_or("one ) too many")?;
                    stack
                        .last_mut()
                        .ok_or("one ) too many")?
                        .push(Node::List(done));
                }
                '"' => {
                    let mut skip = false;
                    let end = rest[1..]
                        .find(|c| {
                            let end = c == '"' && !skip;
                            skip = c == '\\' && !skip;
                            end
                        })
                        .ok_or("a text without an end")?;
                    used = end + 2;
                    let word = Node::Word(rest[1..=end].to_owned());
                    stack.last_mut().ok_or("text outside")?.push(word);
                }
                _ => {
                    used = rest
                        .find(|c: char| c.is_whitespace() || "()\"".contains(c))
                        .unwrap_or(rest.len());
                    let word = Node::Word(rest[..used].to_owned());
                    stack.last_mut().ok_or("text outside")?.push(word);
                }
            }
            rest = rest[used..].trim_start();
        }
        match (
            stack.len(),
            stack.pop().and_then(|top| top.into_iter().next()),
        ) {
            (1, Some(node)) => Ok(node),
            _ => Err("a list without an end".into()),
        }
    }

    pub fn items(&self) -> &[Node] {
        match self {
            Node::List(items) => items,
            Node::Word(_) => &[],
        }
    }

    pub fn word(&self) -> &str {
        match self {
            Node::Word(word) => word,
            Node::List(_) => "",
        }
    }

    /// The word at that place of a list, empty when there is none.
    pub fn at(&self, i: usize) -> &str {
        self.items().get(i).map_or("", Node::word)
    }

    pub fn every<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Node> {
        self.items().iter().filter(move |n| n.at(0) == key)
    }

    pub fn find(&self, key: &str) -> Option<&Node> {
        self.items().iter().find(|n| n.at(0) == key)
    }

    pub fn first(&self, key: &str) -> Result<&Node, Error> {
        self.find(key)
            .ok_or_else(|| format!("({} ...) has no ({key} ...)", self.at(0)).into())
    }

    pub fn numbers(&self, key: &str) -> Result<Vec<f64>, Error> {
        let node = self.first(key)?;
        node.items()[1..]
            .iter()
            .map(|n| {
                let word = n.word();
                word.parse()
                    .map_err(|_| format!("({key} ...): {word:?} is no number").into())
            })
            .collect()
    }

    pub fn field(&self, name: &str) -> &str {
        self.every("property")
            .find(|p| p.at(1) == name)
            .map_or("", |p| p.at(2))
    }
}

/// The pins of every part of a schematic: reference, then number and name.
pub type Pins = Vec<(String, Vec<(String, String)>)>;

pub fn pin_names(sheet: &Node) -> Result<Pins, Error> {
    let library = sheet.first("lib_symbols")?;
    let mut parts: Pins = vec![];
    for symbol in sheet.every("symbol") {
        let id = symbol.first("lib_id")?.at(1);
        let master = library
            .every("symbol")
            .find(|s| s.at(1) == id)
            .ok_or_else(|| format!("no symbol {id}"))?;
        let mut pins: Vec<(String, String)> = vec![];
        for pin in master.every("symbol").flat_map(|unit| unit.every("pin")) {
            let (number, name) = (pin.first("number")?.at(1), pin.first("name")?.at(1));
            match pins.iter_mut().find(|p| p.0 == number) {
                Some(known) => known.1 = name.to_owned(),
                None => pins.push((number.to_owned(), name.to_owned())),
            }
        }
        let reference = symbol.field("Reference");
        match parts.iter_mut().find(|p| p.0 == reference) {
            Some(known) => known.1 = pins,
            None => parts.push((reference.to_owned(), pins)),
        }
    }
    Ok(parts)
}

// ---------------------------------------------------------------- a board

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Width and height.
    Flat(f64, f64),
    /// Drill and diameter.
    Round(f64, f64),
    /// Width and height of the hole, then of the pad.
    Slot([f64; 4]),
}

impl Kind {
    pub fn through(&self) -> bool {
        !matches!(self, Kind::Flat(..))
    }

    /// Width and height of the copper.
    pub fn size(&self) -> (f64, f64) {
        match *self {
            Kind::Flat(w, h) | Kind::Slot([_, _, w, h]) => (w, h),
            Kind::Round(_, d) => (d, d),
        }
    }

    fn turned(&self) -> Kind {
        match *self {
            Kind::Flat(w, h) => Kind::Flat(h, w),
            Kind::Slot([a, b, w, h]) => Kind::Slot([b, a, h, w]),
            ref round => round.clone(),
        }
    }

    fn json(&self) -> Value {
        match *self {
            Kind::Flat(w, h) => json!(["s", w, h]),
            Kind::Round(drill, d) => json!(["t", drill, d]),
            Kind::Slot([a, b, w, h]) => json!(["t", a, h, [a, b, w, h]]),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Pad {
    pub number: String,
    pub name: String,
    pub net: Option<String>,
    pub x: f64,
    pub y: f64,
    pub kind: Kind,
}

#[derive(Debug, Clone)]
pub struct Part {
    pub reference: String,
    pub value: String,
    /// Name of the 3D model, which is the name of the footprint for the tools.
    pub fp: String,
    pub front: bool,
    pub x: f64,
    pub y: f64,
    /// From the direction in which the model of the part is drawn, looking at its own side.
    pub angle: i32,
    pub pads: Vec<Pad>,
    pub mpn: String,
    pub fields: Vec<(String, String)>,
    /// As KiCad writes it.
    pub footprint: String,
    pub rotation: f64,
}

impl Part {
    pub fn field(&self, name: &str) -> &str {
        self.fields
            .iter()
            .find(|f| f.0 == name)
            .map_or("", |f| &f.1)
    }

    pub fn side(&self) -> &'static str {
        if self.front { "F" } else { "B" }
    }
}

#[derive(Debug)]
pub struct Board {
    pub name: String,
    pub title: String,
    /// Least clearance of the project.
    pub limit: f64,
    /// No copper closer to the middle of a screw: an M2 washer is 5 mm wide, and a screw wears the solder mask off.
    pub near: f64,
    /// Inner layers with their Gerber endings.
    pub inner: Vec<(String, &'static str)>,
    /// Left, lower, right and upper edge.
    pub bounds: [f64; 4],
    /// x, y and drill.
    pub vias: Vec<(f64, f64, f64)>,
    pub keep: Vec<(Vec<(f64, f64)>, String)>,
    pub parts: Vec<Part>,
    /// x, y and diameter of the screws only, the pegs of the plugs are smaller.
    pub holes: Vec<(f64, f64, f64)>,
    /// The same of every hole without copper.
    pub bare: Vec<(f64, f64, f64)>,
    shift: (f64, f64),
}

/// Rounds the way the numbers are written, to that many places.
pub fn round(v: f64, places: usize) -> f64 {
    let v: f64 = format!("{v:.places$}").parse().unwrap_or(v);
    v + 0.0 // no -0
}

/// R2 stands before R10.
fn order(reference: &str) -> Vec<(String, Option<u64>)> {
    let mut out = vec![];
    let mut rest = reference;
    loop {
        let text = rest
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(rest.len());
        let (word, tail) = rest.split_at(text);
        let end = tail
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(tail.len());
        out.push((word.to_owned(), tail[..end].parse().ok()));
        rest = &tail[end..];
        if rest.is_empty() {
            return out;
        }
    }
}

fn pair(numbers: &[f64]) -> Result<(f64, f64), Error> {
    match numbers {
        [a, b, ..] => Ok((*a, *b)),
        _ => Err("two numbers expected".into()),
    }
}

impl Board {
    pub fn read(name: &str) -> Result<Board, Error> {
        Board::read_from(name, &projects())
    }

    pub fn all() -> Result<Vec<Board>, Error> {
        names().map(Board::read).collect()
    }

    pub fn read_from(name: &str, directory: &Path) -> Result<Board, Error> {
        let name = known(name)?;
        let file = |kind: &str| directory.join(format!("desk-{name}.kicad_{kind}"));
        let (pcb, sheet) = (Node::read(&file("pcb"))?, Node::read(&file("sch"))?);
        let project: Value = serde_json::from_str(&std::fs::read_to_string(file("pro"))?)?;
        let limit = project["board"]["design_settings"]["rules"]["min_clearance"]
            .as_f64()
            .ok_or_else(|| format!("{name}: no min_clearance in the project"))?;

        let mut inner = vec![];
        for layer in &pcb.first("layers")?.items()[1..] {
            let Some(copper) = layer.at(1).strip_suffix(".Cu") else {
                continue;
            };
            if copper.starts_with("In") {
                let ending = INNER.iter().find(|i| i.0 == copper);
                let ending = ending.ok_or_else(|| format!("{name}: no ending for {copper}"))?;
                inner.push((copper.to_owned(), ending.1));
            }
        }

        let mut edge = vec![];
        for shape in pcb.items().iter().filter(|s| s.at(0).starts_with("gr_")) {
            if shape.first("layer")?.at(1) == "Edge.Cuts" {
                for key in ["start", "end", "mid"] {
                    if shape.find(key).is_some() {
                        edge.push(pair(&shape.numbers(key)?)?);
                    }
                }
            }
        }
        let least = |f: fn(&(f64, f64)) -> f64| edge.iter().map(f).fold(f64::INFINITY, f64::min);
        let most = |f: fn(&(f64, f64)) -> f64| edge.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
        let (left, right, top, bottom) =
            (least(|p| p.0), most(|p| p.0), least(|p| p.1), most(|p| p.1));
        if !left.is_finite() {
            return Err(format!("{name}: no outline").into());
        }
        let &(_, x0, y1) = CORNER
            .iter()
            .find(|c| c.0 == name)
            .ok_or("a board without a corner")?;

        let mut board = Board {
            name: name.to_owned(),
            title: sheet.first("title_block")?.first("title")?.at(1).to_owned(),
            limit,
            near: 3.0,
            inner,
            bounds: [
                x0,
                round(y1 - bottom + top, 4),
                round(x0 + right - left, 4),
                y1,
            ],
            vias: vec![],
            keep: vec![],
            parts: vec![],
            holes: vec![],
            bare: vec![],
            shift: (x0 - left, y1 + top),
        };
        for via in pcb.every("via") {
            let (x, y) = pair(&via.numbers("at")?)?;
            let (x, y) = board.place(x, y);
            board.vias.push((x, y, via.numbers("drill")?[0]));
        }
        for zone in pcb.every("zone") {
            let named = zone.find("name").is_some_and(|n| n.at(1) == "KEEPOUT");
            if zone.find("keepout").is_none() || !named {
                continue;
            }
            let mut points = vec![];
            for p in zone.first("polygon")?.first("pts")?.every("xy") {
                points.push(board.place(p.at(1).parse()?, p.at(2).parse()?));
            }
            let side = zone.first("layer")?.at(1).chars().take(1).collect();
            board.keep.push((points, side));
        }
        let pins = pin_names(&sheet)?;
        for footprint in pcb.every("footprint") {
            let reference = footprint.field("Reference");
            board
                .add(footprint, &pins)
                .map_err(|e| format!("{name} {reference}: {e}"))?;
        }
        // KiCad saves them in no useful order.
        board.parts.sort_by_cached_key(|p| order(&p.reference));
        Ok(board)
    }

    /// From the coordinates of KiCad to those of the module.
    pub fn place(&self, x: f64, y: f64) -> (f64, f64) {
        (round(self.shift.0 + x, 4), round(self.shift.1 - y, 4))
    }

    pub fn size(&self) -> (f64, f64) {
        let [x0, y0, x1, y1] = self.bounds;
        (x1 - x0, y1 - y0)
    }

    pub fn part(&self, reference: &str) -> Result<&Part, Error> {
        self.parts
            .iter()
            .find(|p| p.reference == reference)
            .ok_or_else(|| format!("{}: no part {reference}", self.name).into())
    }

    #[expect(clippy::cast_possible_truncation, reason = "an angle in degrees")]
    fn add(&mut self, f: &Node, names: &Pins) -> Done {
        let reference = f.field("Reference");
        let at = f.first("transform")?;
        if at.numbers("scale")? != [1.0, 1.0] {
            return Err("a scaled or mirrored footprint is not supported".into());
        }
        let (x, y) = pair(&at.numbers("translate")?)?;
        let rotation = at.numbers("rotate")?[0];
        let (s, c) = rotation.to_radians().sin_cos();
        let board: &Board = self;
        let spot = |u: f64, v: f64| board.place(x + u * c + v * s, y - u * s + v * c);

        let only_board = |a: &Node| a.items().iter().any(|w| w.word() == "board_only");
        if f.find("attr").is_some_and(only_board) {
            let mut bare = vec![];
            for pad in f.every("pad") {
                let (u, v) = pair(&pad.numbers("at")?)?;
                let (x, y) = spot(u, v);
                bare.push((x, y, pad.numbers("drill")?[0]));
            }
            self.holes.extend(bare.iter().filter(|h| h.2 > 2.0));
            self.bare.extend(bare);
            return Ok(());
        }

        let pins = names.iter().find(|n| n.0 == reference).map(|n| &n.1);
        let pins = pins.ok_or("not in the schematic")?;
        let mut pads = vec![];
        for p in f.every("pad") {
            let number = p.at(1);
            let at = p.numbers("at")?;
            let turned = match at.get(2).unwrap_or(&0.0).rem_euclid(180.0) {
                0.0 => false,
                90.0 => true,
                _ => return Err(format!("pad {number}: only right angles are supported").into()),
            };
            let across = |(a, b): (f64, f64)| if turned { (b, a) } else { (a, b) };
            let (w, h) = across(pair(&p.numbers("size")?)?);
            let kind = match p.find("drill") {
                None => Kind::Flat(w, h),
                Some(d) if d.at(1) == "oval" => {
                    let (a, b) = across((d.at(2).parse()?, d.at(3).parse()?));
                    Kind::Slot([a, b, w, h])
                }
                Some(d) => Kind::Round(d.at(1).parse()?, h),
            };
            // KiCad puts the path of the sheet before a name that is only written on a wire.
            let net = p.find("net").and_then(|n| n.items().last());
            let net = net.map_or("", Node::word);
            let net = net.strip_prefix('/').unwrap_or(net);
            let open = net.is_empty() || net.starts_with("unconnected-(");
            let name = pins.iter().find(|n| n.0 == number);
            let name = name.ok_or_else(|| format!("pad {number} is not in the symbol"))?;
            let (x, y) = spot(at[0], at[1]);
            pads.push(Pad {
                number: number.to_owned(),
                name: name.1.clone(),
                net: (!open).then(|| net.to_owned()),
                x,
                y,
                kind,
            });
        }
        let model = f.first("model")?;
        let front = f.first("layer")?.at(1).starts_with('F');
        // The model is drawn at 0 degrees. Seen from the back everything turns the other way.
        let z = model.first("rotate")?.numbers("xyz")?[2];
        let angle = if front {
            rotation - z
        } else {
            180.0 - z - rotation
        };
        let stem = Path::new(model.at(1)).file_stem().unwrap_or_default();
        let (px, py) = board.place(x, y);
        let part = Part {
            reference: reference.to_owned(),
            value: f.field("Value").to_owned(),
            fp: stem.to_string_lossy().into_owned(),
            front,
            x: px,
            y: py,
            angle: (angle.round_ties_even() as i32).rem_euclid(360),
            pads,
            mpn: f.field("Description").to_owned(),
            fields: f
                .every("property")
                .map(|p| (p.at(1).to_owned(), p.at(2).to_owned()))
                .collect(),
            footprint: f.at(1).to_owned(),
            rotation,
        };
        self.parts.push(part);
        Ok(())
    }

    fn json(&self) -> Value {
        let parts: Vec<Value> = self
            .parts
            .iter()
            .map(|p| {
                let pad = |p: &Pad| json!([p.number, p.name, p.net, p.x, p.y, p.kind.json()]);
                let fields: serde_json::Map<String, Value> = p
                    .fields
                    .iter()
                    .map(|(k, v)| (k.clone(), json!(v)))
                    .collect();
                json!({
                    "ref": p.reference, "val": p.value, "fp": p.fp, "side": p.side(),
                    "x": p.x, "y": p.y, "angle": p.angle, "pads": p.pads.iter().map(pad).collect::<Vec<_>>(),
                    "mpn": p.mpn, "fields": fields, "footprint": p.footprint, "rotation": p.rotation,
                })
            })
            .collect();
        let inner: serde_json::Map<String, Value> = self
            .inner
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        json!({
            "title": self.title, "limit": self.limit, "near": self.near, "inner": inner,
            "box": self.bounds, "vias": self.vias, "keep": self.keep, "holes": self.holes, "parts": parts,
        })
    }
}

/// Of every footprint the first part that has it.
fn first_of(boards: &[Board]) -> Vec<&Part> {
    let mut out: Vec<&Part> = vec![];
    for part in boards.iter().flat_map(|b| &b.parts) {
        if !out.iter().any(|p| p.fp == part.fp) {
            out.push(part);
        }
    }
    out
}

/// The pads of a part in the direction in which its model is drawn, from the middle.
pub fn canon(part: &Part) -> Result<Vec<Pad>, Error> {
    let k = if part.front { 1.0 } else { -1.0 };
    let (c, s) = right_angle(part.angle)?;
    let turn = |p: &Pad| {
        let (u, v) = (k * (p.x - part.x), p.y - part.y);
        let kind = if s == 0.0 {
            p.kind.clone()
        } else {
            p.kind.turned()
        };
        Pad {
            x: round(c * u + s * v, 4),
            y: round(c * v - s * u, 4),
            kind,
            ..p.clone()
        }
    };
    Ok(part.pads.iter().map(turn).collect())
}

/// Cosine and sine.
pub fn right_angle(angle: i32) -> Result<(f64, f64), Error> {
    match angle {
        0 => Ok((1.0, 0.0)),
        90 => Ok((0.0, 1.0)),
        180 => Ok((-1.0, 0.0)),
        270 => Ok((0.0, -1.0)),
        _ => Err(format!("a part at {angle} degrees is not supported").into()),
    }
}

/// Everything above for the CAD scripts, which are Python: hardware/platform/cad/boards.py reads it.
pub fn data() -> Done {
    let boards = Board::all()?;
    let mut shapes = serde_json::Map::new();
    for part in first_of(&boards) {
        let pads = canon(part)?;
        let pad = |p: &Pad| json!([p.name, p.x, p.y, p.number, p.kind.json()]);
        shapes.insert(part.fp.clone(), pads.iter().map(pad).collect());
    }
    let cable = |c: &Cable| json!([c.name, c.from.0, c.from.1, c.to.0, c.to.1, c.wires]);
    let named: serde_json::Map<String, Value> =
        boards.iter().map(|b| (b.name.clone(), b.json())).collect();
    println!(
        "{}",
        json!({"boards": named, "canon": shapes, "cables": CABLES.iter().map(cable).collect::<Vec<_>>()})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nets(board: &Board, part: &str) -> Vec<(String, Option<String>)> {
        let pads = &board.part(part).unwrap().pads;
        pads.iter()
            .map(|p| (p.number.clone(), p.net.clone()))
            .collect()
    }

    fn net(board: &Board, part: &str, pin: &str) -> String {
        let nets = nets(board, part);
        let pin = nets.into_iter().find(|n| n.0 == pin).unwrap();
        pin.1.unwrap_or_default()
    }

    /// A part with two legs between these nets, whichever way round.
    fn between(board: &Board, part: &str, a: &str, b: &str) {
        let mut on: Vec<_> = nets(board, part).into_iter().filter_map(|n| n.1).collect();
        let mut meant = [a.to_owned(), b.to_owned()];
        on.sort();
        meant.sort();
        assert_eq!(on, meant, "{part}");
    }

    #[test]
    fn the_buzzer_and_the_menu_are_wired_as_meant() {
        let b = Board::read("main").unwrap();
        for (part, pin, meant) in [
            ("A1", "1", "BUZZER"),   // GP0 of the Pico
            ("A1", "15", "MENU_SW"), // GP11
            ("J6", "15", "MENU_SW"),
            ("J6", "8", "TFT_RST"),
            ("Q3", "1", "BUZ_G"),
            ("Q3", "2", "GND"),
            ("Q3", "3", "BUZ_N"),
            ("BZ1", "1", "BUZ_P"),
            ("BZ1", "2", "BUZ_N"),
            ("BZ1", "3", ""),
            ("BZ1", "4", ""),
            ("D7", "1", "BUZ_P"), // cathode to +
            ("D7", "2", "BUZ_N"),
            ("U2", "1", "V5_OK"),
            ("U8", "10", "V5_OK"),
        ] {
            assert_eq!(net(&b, part, pin), meant, "{part}.{pin}");
        }
        between(&b, "R83", "+3V3", "TFT_RST");
        between(&b, "C63", "TFT_RST", "GND");
        between(&b, "R81", "BUZZER", "BUZ_G");
        between(&b, "R82", "BUZ_G", "GND");
        between(&b, "R80", "+5V_PICO", "BUZ_P");
        between(&b, "R84", "+3V3", "V5_OK");
        let part = |name| b.part(name).unwrap();
        assert_eq!(part("R80").field("LCSC"), "C2759213"); // 10 ohms, 500 mW
        assert_eq!(part("R80").field("MPN"), "HP06W2F100JT5E");
        assert_eq!(part("BZ1").field("LCSC"), "C94599");
        assert_eq!((part("BZ1").front, part("BZ1").angle), (true, 180));
        assert_eq!(part("R83").value, "10k");
        assert_eq!(part("C63").value.split(' ').next(), Some("1u"));
        // The clamp stays beside the coil.
        for i in 0..2 {
            let (a, b) = (&part("D7").pads[i], &part("BZ1").pads[i]);
            assert!(a.number == b.number && (a.x - b.x).hypot(a.y - b.y) < 5.0);
        }
        let pcb = Node::read(&projects().join("desk-main.kicad_pcb")).unwrap();
        let revision = |t: &Node| t.at(1).strip_prefix("main r").and_then(|r| r.parse().ok());
        assert!(
            pcb.every("gr_text")
                .filter_map(revision)
                .any(|r: u32| r >= 9)
        );
    }

    #[test]
    fn thermal_vias_surround_the_ground_lands() {
        // A layout without any via must not pass only because it has no open holes.
        for (name, part, least) in [
            ("main", "U1", 2),
            ("main", "U4", 6),
            ("lever", "U1", 12),
            ("lever", "U6", 6),
        ] {
            let board = Board::read(name).unwrap();
            let pcb = Node::read(&projects().join(format!("desk-{name}.kicad_pcb"))).unwrap();
            let pad = board
                .part(part)
                .unwrap()
                .pads
                .iter()
                .find(|p| p.name == "EP");
            let pad = pad.unwrap();
            assert_eq!(pad.net.as_deref(), Some("GND"));
            let (w, h) = pad.kind.size();
            let mut near = vec![];
            for via in pcb.every("via") {
                let net = via.find("net").and_then(|n| n.items().last());
                if net.is_none_or(|n| n.word() != "GND") || via.numbers("drill").unwrap()[0] < 0.3 {
                    continue;
                }
                let at = via.numbers("at").unwrap();
                let (x, y) = board.place(at[0], at[1]);
                let (dx, dy) = ((x - pad.x).abs() - w / 2.0, (y - pad.y).abs() - h / 2.0);
                if dx.max(0.0).hypot(dy.max(0.0)) <= 1.5 {
                    near.push(x);
                }
            }
            assert!(near.len() >= least, "{name} {part}: {near:?}");
            assert!(near.iter().any(|x| *x < pad.x) && near.iter().any(|x| *x > pad.x));
        }
    }

    #[test]
    fn a_part_turned_in_kicad_keeps_its_pads_and_its_model() {
        let folder = tempfile::tempdir().unwrap();
        for kind in ["pro", "sch", "pcb"] {
            let file = format!("desk-lid.kicad_{kind}");
            let mut text = std::fs::read_to_string(projects().join(&file)).unwrap();
            if kind == "pcb" {
                let start = text.find("(footprint \"dragon-lid:J1\"").unwrap();
                let end = text[start..]
                    .find("\n\t(footprint")
                    .map_or(text.len(), |e| start + e);
                // KiCad stores the angle of a pad together with that of its part.
                let pad = regex_lite::Regex::new(r#"(\(pad "[^"]*"[^(]*\(at [-.\d]+ [-.\d]+)\)"#)
                    .unwrap();
                let turned = text[start..end].replacen("(rotate 0)", "(rotate 90)", 1);
                let turned = pad.replace_all(&turned, "$1 90)").into_owned();
                assert_ne!(turned, text[start..end]);
                text.replace_range(start..end, &turned);
            }
            std::fs::write(folder.path().join(file), text).unwrap();
        }
        let old = Board::read("lid").unwrap();
        let new = Board::read_from("lid", folder.path()).unwrap();
        let (old, new) = (old.part("J1").unwrap(), new.part("J1").unwrap());
        // A quarter turn to the left, seen from the front.
        for (a, b) in old.pads.iter().zip(&new.pads) {
            let (u, v) = (a.x - old.x, a.y - old.y);
            assert!((b.x - (old.x - v)).abs() < 1e-3 && (b.y - (old.y + u)).abs() < 1e-3);
        }
        for (a, b) in canon(old).unwrap().iter().zip(canon(new).unwrap()) {
            assert_eq!((&a.number, a.x, a.y), (&b.number, b.x, b.y));
        }
    }
}
