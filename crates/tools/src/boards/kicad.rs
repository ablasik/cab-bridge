//! The boards as the tools see them, read from the KiCad projects. KiCad is the source, nothing here writes to it.
//!
//! Millimetres, y up, seen from the front of each board.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use geo::{Coord, Rect};
use serde_json::Value;

use crate::{Done, Error, root};

/// The boards of the desk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Name {
    Panel,
    Knobs,
    Lid,
    Main,
    Lever,
}

impl Name {
    pub const ALL: [Self; 5] = [Self::Panel, Self::Knobs, Self::Lid, Self::Main, Self::Lever];

    pub fn id(self) -> &'static str {
        match self {
            Self::Panel => "panel",
            Self::Knobs => "knobs",
            Self::Lid => "lid",
            Self::Main => "main",
            Self::Lever => "lever",
        }
    }

    /// Where its upper left corner lies in the coordinates of its module, which the housing and the desk model use.
    fn corner(self) -> Coord {
        let (x, y) = match self {
            Self::Panel => (-65.0, 31.0),
            Self::Knobs => (40.2, 28.6),
            Self::Lid => (-38.5, 8.0),
            Self::Main => (-45.0, 107.5),
            Self::Lever => (-40.0, 6.0),
        };
        Coord { x, y }
    }
}

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.pad(self.id())
    }
}

/// `main`, or `desk-main` as KiCad calls the project.
impl std::str::FromStr for Name {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self, Error> {
        let short = name.strip_prefix("desk-").unwrap_or(name);
        Self::ALL
            .into_iter()
            .find(|n| n.id() == short)
            .ok_or_else(|| format!("Unknown board: {name}").into())
    }
}

/// A copper layer inside a board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inner {
    First,
    Second,
}

impl Inner {
    /// As KiCad calls it.
    fn id(self) -> &'static str {
        match self {
            Self::First => "In1",
            Self::Second => "In2",
        }
    }

    /// The Gerber ending JLCPCB names for it.
    pub fn ending(self) -> &'static str {
        match self {
            Self::First => "G2L",
            Self::Second => "G3L",
        }
    }
}

/// A plug on a board.
pub struct Plug {
    pub board: Name,
    pub reference: String,
}

/// What a cable leads to.
pub enum End {
    Plug(Plug),
    /// A bought part.
    Part(String),
}

impl End {
    /// The board or the bought part.
    pub fn id(&self) -> &str {
        match self {
            Self::Plug(plug) => plug.board.id(),
            Self::Part(name) => name,
        }
    }

    pub fn plug(&self) -> Option<&Plug> {
        match self {
            Self::Plug(plug) => Some(plug),
            Self::Part(_) => None,
        }
    }
}

pub struct Cable {
    pub name: String,
    pub from: Plug,
    pub to: End,
    /// Colours from pin 1 on.
    pub wires: Vec<String>,
}

impl Cable {
    pub fn count(&self) -> usize {
        self.wires.len()
    }
}

pub fn pcb() -> PathBuf {
    root().join("hardware/platform/pcb")
}

pub fn projects() -> PathBuf {
    pcb().join("kicad")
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
    List(Vec<Self>),
}

impl Node {
    pub fn read(path: &Path) -> Result<Self, Error> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()).into())
    }

    pub fn parse(text: &str) -> Result<Self, Error> {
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
                        .push(Self::List(done));
                }
                '"' => {
                    let mut skip = false;
                    let inner = rest.strip_prefix('"').unwrap_or_default();
                    let end = inner
                        .find(|c| {
                            let end = c == '"' && !skip;
                            skip = c == '\\' && !skip;
                            end
                        })
                        .ok_or("a text without an end")?;
                    used = end + 2;
                    let text = inner.get(..end).ok_or("a text without an end")?;
                    let word = Self::Word(text.to_owned());
                    stack.last_mut().ok_or("text outside")?.push(word);
                }
                _ => {
                    used = rest
                        .find(|c: char| c.is_whitespace() || "()\"".contains(c))
                        .unwrap_or(rest.len());
                    let text = rest.get(..used).unwrap_or(rest);
                    let word = Self::Word(text.to_owned());
                    stack.last_mut().ok_or("text outside")?.push(word);
                }
            }
            rest = rest.get(used..).unwrap_or_default().trim_start();
        }
        match (
            stack.len(),
            stack.pop().and_then(|top| top.into_iter().next()),
        ) {
            (1, Some(node)) => Ok(node),
            _ => Err("a list without an end".into()),
        }
    }

    pub fn items(&self) -> &[Self] {
        match self {
            Self::List(items) => items,
            Self::Word(_) => &[],
        }
    }

    pub fn word(&self) -> &str {
        match self {
            Self::Word(word) => word,
            Self::List(_) => "",
        }
    }

    /// The word at that place of a list, empty when there is none.
    pub fn at(&self, i: usize) -> &str {
        self.items().get(i).map_or("", Self::word)
    }

    pub fn every<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Self> {
        self.items().iter().filter(move |n| n.at(0) == key)
    }

    pub fn find(&self, key: &str) -> Option<&Self> {
        self.items().iter().find(|n| n.at(0) == key)
    }

    pub fn first(&self, key: &str) -> Result<&Self, Error> {
        self.find(key)
            .ok_or_else(|| format!("({} ...) has no ({key} ...)", self.at(0)).into())
    }

    pub fn numbers(&self, key: &str) -> Result<Vec<f64>, Error> {
        let node = self.first(key)?;
        node.items()
            .iter()
            .skip(1)
            .map(|n| {
                let word = n.word();
                word.parse()
                    .map_err(|e| format!("({key} ...): {word:?} is no number: {e}").into())
            })
            .collect()
    }

    /// The first of the numbers.
    pub fn number(&self, key: &str) -> Result<f64, Error> {
        let first = self.numbers(key)?.first().copied();
        first.ok_or_else(|| format!("({key} ...) has no number").into())
    }

    pub fn field(&self, name: &str) -> &str {
        self.every("property")
            .find(|p| p.at(1) == name)
            .map_or("", |p| p.at(2))
    }
}

#[derive(Debug, Clone)]
pub struct PinName {
    pub number: String,
    pub name: String,
}

/// The pins of a part in a schematic.
#[derive(Debug, Clone)]
pub struct Pins {
    pub reference: String,
    pub pins: Vec<PinName>,
}

pub fn pin_names(sheet: &Node) -> Result<Vec<Pins>, Error> {
    let library = sheet.first("lib_symbols")?;
    let mut parts: Vec<Pins> = vec![];
    for symbol in sheet.every("symbol") {
        let id = symbol.first("lib_id")?.at(1);
        let master = library
            .every("symbol")
            .find(|s| s.at(1) == id)
            .ok_or_else(|| format!("no symbol {id}"))?;
        let mut pins: Vec<PinName> = vec![];
        for pin in master.every("symbol").flat_map(|unit| unit.every("pin")) {
            let (number, name) = (pin.first("number")?.at(1), pin.first("name")?.at(1));
            match pins.iter_mut().find(|p| p.number == number) {
                Some(known) => name.clone_into(&mut known.name),
                None => pins.push(PinName {
                    number: number.to_owned(),
                    name: name.to_owned(),
                }),
            }
        }
        let reference = symbol.field("Reference");
        match parts.iter_mut().find(|p| p.reference == reference) {
            Some(known) => known.pins = pins,
            None => parts.push(Pins {
                reference: reference.to_owned(),
                pins,
            }),
        }
    }
    Ok(parts)
}

// ---------------------------------------------------------------- a board

/// Width and height, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    /// As it is after a quarter turn.
    fn turned(self) -> Self {
        Self {
            width: self.height,
            height: self.width,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// The copper of a pad without a hole.
    Flat(Size),
    Round {
        drill: f64,
        diameter: f64,
    },
    Slot {
        drill: Size,
        pad: Size,
    },
}

impl Kind {
    pub fn through(&self) -> bool {
        !matches!(self, Self::Flat(_))
    }

    /// Width and height of the copper.
    pub fn size(&self) -> Size {
        match *self {
            Self::Flat(size) | Self::Slot { pad: size, .. } => size,
            Self::Round { diameter, .. } => Size {
                width: diameter,
                height: diameter,
            },
        }
    }

    fn turned(&self) -> Self {
        match *self {
            Self::Flat(size) => Self::Flat(size.turned()),
            Self::Slot { drill, pad } => Self::Slot {
                drill: drill.turned(),
                pad: pad.turned(),
            },
            Self::Round { .. } => self.clone(),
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

/// A field of a footprint.
#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub value: String,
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
    pub fields: Vec<Field>,
    /// As KiCad writes it.
    pub footprint: String,
    pub rotation: f64,
}

impl Part {
    pub fn field(&self, name: &str) -> &str {
        self.fields
            .iter()
            .find(|f| f.name == name)
            .map_or("", |f| &f.value)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Edges {
    pub left: f64,
    pub lower: f64,
    pub right: f64,
    pub upper: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hole {
    pub x: f64,
    pub y: f64,
    pub d: f64,
}

/// An area without copper.
#[derive(Debug)]
pub struct Keepout {
    pub outline: Vec<Coord>,
    /// On the front layer, else it counts for the back.
    pub front: bool,
}

#[derive(Debug)]
pub struct Board {
    pub name: Name,
    pub title: String,
    /// Least clearance of the project.
    pub limit: f64,
    /// No copper closer to the middle of a screw: an M2 washer is 5 mm wide, and a screw wears the solder mask off.
    pub near: f64,
    pub inner: Vec<Inner>,
    pub bounds: Edges,
    pub vias: Vec<Hole>,
    pub keep: Vec<Keepout>,
    pub parts: Vec<Part>,
    /// Those of the screws only, the pegs of the plugs are smaller.
    pub holes: Vec<Hole>,
    /// Every hole without copper.
    pub bare: Vec<Hole>,
    /// What `place` adds to the coordinates of KiCad.
    pub shift: Coord,
}

/// Rounds the way the numbers are written, to that many places.
pub fn round(v: f64, places: usize) -> f64 {
    let v: f64 = format!("{v:.places$}").parse().unwrap_or(v);
    v + 0.0 // no -0
}

/// Letters of a reference and the number after them.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Chunk {
    word: String,
    number: Option<u64>,
}

/// R2 stands before R10.
fn order(reference: &str) -> Vec<Chunk> {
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
        let (digits, after) = tail.split_at(end);
        out.push(Chunk {
            word: word.to_owned(),
            number: digits.parse().ok(),
        });
        rest = after;
        if rest.is_empty() {
            return out;
        }
    }
}

/// The first two numbers of a list, as a place.
fn point(numbers: &[f64]) -> Result<Coord, Error> {
    match numbers {
        [x, y, ..] => Ok(Coord { x: *x, y: *y }),
        _ => Err("two numbers expected".into()),
    }
}

fn inner_layers(name: Name, pcb: &Node) -> Result<Vec<Inner>, Error> {
    let mut inner = vec![];
    for layer in pcb.first("layers")?.items().iter().skip(1) {
        let Some(copper) = layer.at(1).strip_suffix(".Cu") else {
            continue;
        };
        if copper.starts_with("In") {
            let known = [Inner::First, Inner::Second]
                .into_iter()
                .find(|i| i.id() == copper);
            let known = known.ok_or_else(|| format!("{name}: no ending for {copper}"))?;
            inner.push(known);
        }
    }
    Ok(inner)
}

/// The box around the outline, in the coordinates of KiCad.
fn outline_box(name: Name, pcb: &Node) -> Result<Rect, Error> {
    let mut edge = vec![];
    for shape in pcb.items().iter().filter(|s| s.at(0).starts_with("gr_")) {
        if shape.first("layer")?.at(1) == "Edge.Cuts" {
            for key in ["start", "end", "mid"] {
                if shape.find(key).is_some() {
                    edge.push(point(&shape.numbers(key)?)?);
                }
            }
        }
    }
    if edge.is_empty() {
        return Err(format!("{name}: no outline").into());
    }
    let least = |f: fn(&Coord) -> f64| edge.iter().map(f).fold(f64::INFINITY, f64::min);
    let most = |f: fn(&Coord) -> f64| edge.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
    let min = Coord {
        x: least(|p| p.x),
        y: least(|p| p.y),
    };
    let max = Coord {
        x: most(|p| p.x),
        y: most(|p| p.y),
    };
    Ok(Rect::new(min, max))
}

fn placed(shift: Coord, at: Coord) -> Coord {
    Coord {
        x: round(shift.x + at.x, 4),
        y: round(shift.y - at.y, 4),
    }
}

/// Where a footprint lies on the board and how it is turned.
struct Frame {
    shift: Coord,
    origin: Coord,
    turn: Turn,
}

impl Frame {
    /// From the footprint to the coordinates of the module.
    fn spot(&self, local: Coord) -> Coord {
        let (Turn { cos, sin }, Coord { x: u, y: v }) = (self.turn, local);
        let at = Coord {
            x: self.origin.x + u * cos + v * sin,
            y: self.origin.y - u * sin + v * cos,
        };
        placed(self.shift, at)
    }

    fn hole(&self, pad: &Node) -> Result<Hole, Error> {
        let at = self.spot(point(&pad.numbers("at")?)?);
        Ok(Hole {
            x: at.x,
            y: at.y,
            d: pad.number("drill")?,
        })
    }

    fn pad(&self, p: &Node, pins: &[PinName]) -> Result<Pad, Error> {
        let number = p.at(1);
        let at = p.numbers("at")?;
        let turned = match at.get(2).unwrap_or(&0.0).rem_euclid(180.0) {
            0.0 => false,
            90.0 => true,
            _ => return Err(format!("pad {number}: only right angles are supported").into()),
        };
        let kind = pad_kind(p, turned)?;
        // KiCad puts the path of the sheet before a name that is only written on a wire.
        let net = p.find("net").and_then(|n| n.items().last());
        let net = net.map_or("", Node::word);
        let net = net.strip_prefix('/').unwrap_or(net);
        let open = net.is_empty() || net.starts_with("unconnected-(");
        let name = pins.iter().find(|n| n.number == number);
        let name = name.ok_or_else(|| format!("pad {number} is not in the symbol"))?;
        let spot = self.spot(point(&at)?);
        Ok(Pad {
            number: number.to_owned(),
            name: name.name.clone(),
            net: (!open).then(|| net.to_owned()),
            x: spot.x,
            y: spot.y,
            kind,
        })
    }
}

/// `turned`: the pad stands across its footprint.
fn pad_kind(p: &Node, turned: bool) -> Result<Kind, Error> {
    let across = |size: Size| if turned { size.turned() } else { size };
    let size = point(&p.numbers("size")?)?;
    let pad = across(Size {
        width: size.x,
        height: size.y,
    });
    Ok(match p.find("drill") {
        None => Kind::Flat(pad),
        Some(d) if d.at(1) == "oval" => {
            let drill = across(Size {
                width: d.at(2).parse()?,
                height: d.at(3).parse()?,
            });
            Kind::Slot { drill, pad }
        }
        Some(d) => Kind::Round {
            drill: d.at(1).parse()?,
            diameter: pad.height,
        },
    })
}

impl Board {
    pub fn read(name: Name) -> Result<Self, Error> {
        Self::read_from(name, &projects())
    }

    pub fn all() -> Result<Vec<Self>, Error> {
        Name::ALL.into_iter().map(Self::read).collect()
    }

    pub fn read_from(name: Name, directory: &Path) -> Result<Self, Error> {
        let file = |kind: &str| directory.join(format!("desk-{name}.kicad_{kind}"));
        let (pcb, sheet) = (Node::read(&file("pcb"))?, Node::read(&file("sch"))?);
        let project: Value = serde_json::from_str(&std::fs::read_to_string(file("pro"))?)?;
        let limit = project
            .pointer("/board/design_settings/rules/min_clearance")
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("{name}: no min_clearance in the project"))?;

        let inner = inner_layers(name, &pcb)?;
        let around = outline_box(name, &pcb)?;
        let (min, max, corner) = (around.min(), around.max(), name.corner());

        let mut board = Self {
            name,
            title: sheet.first("title_block")?.first("title")?.at(1).to_owned(),
            limit,
            near: 3.0,
            inner,
            bounds: Edges {
                left: corner.x,
                lower: round(corner.y - max.y + min.y, 4),
                right: round(corner.x + max.x - min.x, 4),
                upper: corner.y,
            },
            vias: vec![],
            keep: vec![],
            parts: vec![],
            holes: vec![],
            bare: vec![],
            shift: Coord {
                x: corner.x - min.x,
                y: corner.y + min.y,
            },
        };
        board.read_vias(&pcb)?;
        board.read_keepouts(&pcb)?;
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

    fn read_vias(&mut self, pcb: &Node) -> Done {
        for via in pcb.every("via") {
            let at = self.place(point(&via.numbers("at")?)?);
            self.vias.push(Hole {
                x: at.x,
                y: at.y,
                d: via.number("drill")?,
            });
        }
        Ok(())
    }

    fn read_keepouts(&mut self, pcb: &Node) -> Done {
        for zone in pcb.every("zone") {
            let named = zone.find("name").is_some_and(|n| n.at(1) == "KEEPOUT");
            if zone.find("keepout").is_none() || !named {
                continue;
            }
            let mut points = vec![];
            for p in zone.first("polygon")?.first("pts")?.every("xy") {
                let at = Coord {
                    x: p.at(1).parse()?,
                    y: p.at(2).parse()?,
                };
                points.push(self.place(at));
            }
            let front = zone.first("layer")?.at(1).starts_with('F');
            self.keep.push(Keepout {
                outline: points,
                front,
            });
        }
        Ok(())
    }

    /// From the coordinates of KiCad to those of the module.
    pub fn place(&self, at: Coord) -> Coord {
        placed(self.shift, at)
    }

    pub fn size(&self) -> Size {
        let b = &self.bounds;
        Size {
            width: b.right - b.left,
            height: b.upper - b.lower,
        }
    }

    pub fn part(&self, reference: &str) -> Result<&Part, Error> {
        self.parts
            .iter()
            .find(|p| p.reference == reference)
            .ok_or_else(|| format!("{}: no part {reference}", self.name).into())
    }

    /// A footprint that is only on the board: its holes, none of them a part.
    fn add_bare(&mut self, f: &Node, frame: &Frame) -> Done {
        let bare = f
            .every("pad")
            .map(|pad| frame.hole(pad))
            .collect::<Result<Vec<_>, _>>()?;
        self.holes.extend(bare.iter().filter(|h| h.d > 2.0));
        self.bare.extend(bare);
        Ok(())
    }

    #[expect(clippy::cast_possible_truncation, reason = "an angle in degrees")]
    fn add(&mut self, f: &Node, names: &[Pins]) -> Done {
        let reference = f.field("Reference");
        let at = f.first("transform")?;
        if at.numbers("scale")? != [1.0, 1.0] {
            return Err("a scaled or mirrored footprint is not supported".into());
        }
        let origin = point(&at.numbers("translate")?)?;
        let rotation = at.number("rotate")?;
        let (sin, cos) = rotation.to_radians().sin_cos();
        let frame = Frame {
            shift: self.shift,
            origin,
            turn: Turn { cos, sin },
        };

        let only_board = |a: &Node| a.items().iter().any(|w| w.word() == "board_only");
        if f.find("attr").is_some_and(only_board) {
            return self.add_bare(f, &frame);
        }

        let pins = names
            .iter()
            .find(|n| n.reference == reference)
            .map(|n| &n.pins);
        let pins = pins.ok_or("not in the schematic")?;
        let pads = f
            .every("pad")
            .map(|p| frame.pad(p, pins))
            .collect::<Result<Vec<_>, _>>()?;
        let model = f.first("model")?;
        let front = f.first("layer")?.at(1).starts_with('F');
        // The model is drawn at 0 degrees. Seen from the back everything turns the other way.
        let turned = model.first("rotate")?.numbers("xyz")?;
        let z = turned.get(2).ok_or("a model without three angles")?;
        let angle = if front {
            rotation - z
        } else {
            180.0 - z - rotation
        };
        let stem = Path::new(model.at(1)).file_stem().unwrap_or_default();
        let middle = self.place(origin);
        let part = Part {
            reference: reference.to_owned(),
            value: f.field("Value").to_owned(),
            fp: stem.to_string_lossy().into_owned(),
            front,
            x: middle.x,
            y: middle.y,
            angle: (angle.round_ties_even() as i32).rem_euclid(360),
            pads,
            mpn: f.field("Description").to_owned(),
            fields: f
                .every("property")
                .map(|p| Field {
                    name: p.at(1).to_owned(),
                    value: p.at(2).to_owned(),
                })
                .collect(),
            footprint: f.at(1).to_owned(),
            rotation,
        };
        self.parts.push(part);
        Ok(())
    }
}

/// The pads of a part in the direction in which its model is drawn, from the middle.
pub fn canon(part: &Part) -> Result<Vec<Pad>, Error> {
    let k = if part.front { 1.0 } else { -1.0 };
    let Turn { cos: c, sin: s } = right_angle(part.angle)?;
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

/// Cosine and sine of an angle.
#[derive(Debug, Clone, Copy)]
pub struct Turn {
    pub cos: f64,
    pub sin: f64,
}

pub fn right_angle(angle: i32) -> Result<Turn, Error> {
    let turn = |cos, sin| Ok(Turn { cos, sin });
    match angle {
        0 => turn(1.0, 0.0),
        90 => turn(0.0, 1.0),
        180 => turn(-1.0, 0.0),
        270 => turn(0.0, -1.0),
        _ => Err(format!("a part at {angle} degrees is not supported").into()),
    }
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
        let b = Board::read(Name::Main).unwrap();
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
            (Name::Main, "U1", 2),
            (Name::Main, "U4", 6),
            (Name::Lever, "U1", 12),
            (Name::Lever, "U6", 6),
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
            let Size {
                width: w,
                height: h,
            } = pad.kind.size();
            let mut near = vec![];
            for via in pcb.every("via") {
                let net = via.find("net").and_then(|n| n.items().last());
                if net.is_none_or(|n| n.word() != "GND") || via.numbers("drill").unwrap()[0] < 0.3 {
                    continue;
                }
                let at = via.numbers("at").unwrap();
                let Coord { x, y } = board.place(Coord { x: at[0], y: at[1] });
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
                let start = text.find("(footprint \"cabbridge-lid:J1\"").unwrap();
                let rest = text.get(start..).unwrap();
                let end = rest
                    .find("\n\t(footprint")
                    .map_or(text.len(), |e| start + e);
                // KiCad stores the angle of a pad together with that of its part.
                let pad = regex_lite::Regex::new(r#"(\(pad "[^"]*"[^(]*\(at [-.\d]+ [-.\d]+)\)"#)
                    .unwrap();
                let old = text.get(start..end).unwrap();
                let turned = old.replacen("(rotate 0)", "(rotate 90)", 1);
                let turned = pad.replace_all(&turned, "$1 90)").into_owned();
                assert_ne!(turned, old);
                text.replace_range(start..end, &turned);
            }
            std::fs::write(folder.path().join(file), text).unwrap();
        }
        let old = Board::read(Name::Lid).unwrap();
        let new = Board::read_from(Name::Lid, folder.path()).unwrap();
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
