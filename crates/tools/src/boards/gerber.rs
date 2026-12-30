//! Reads the files for the maker back, without KiCad: every net in one piece, no two nets joined, tracks and gaps as
//! wide as the project asks for, no copper at a screw or in a keepout, solder paste away from holes.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufReader, Cursor, Read};

use geo::algorithm::orient::Direction;
use geo::{
    Area, BooleanOps, BoundingRect, Buffer, Coord, Distance, Euclidean, Intersects, Line,
    LineString, MultiPolygon, Orient, Point, Polygon, Rect, unary_union,
};
use gerber_parser::gerber_types::{
    Aperture, ApertureMacro, Command, CoordinateOffset, Coordinates, DCode, ExtendedCode,
    FunctionCode, GCode, InterpolationMode, MacroContent, MacroDecimal, Operation, Polarity,
    QuadrantMode, Unit,
};

use super::kicad::{Board, Hole, Keepout, Kind, Name, Pad, Part, Size};
use crate::Error;

/// Arcs become chords that are this far off at the most, in mm.
const CHORD: f64 = 0.002;

/// Shared area in mm² that is only the grid of the polygon library, which is precise to about 1e-7 mm. A track that
/// cuts across a corner had 9e-4.
const NOISE: f64 = 1e-5;

struct Layer {
    copper: MultiPolygon,
    /// Width of the narrowest track.
    narrowest: Option<f64>,
}

/// The points of an arc after its start. Equal ends are a whole circle.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a small number of chords, at least 1"
)]
fn arc(from: Coord, to: Coord, middle: Coord, clockwise: bool) -> Vec<Coord> {
    let turn = std::f64::consts::TAU;
    let angle = |p: Coord| (p.y - middle.y).atan2(p.x - middle.x);
    let r = (from.x - middle.x).hypot(from.y - middle.y);
    let start = angle(from);
    let mut sweep = (angle(to) - start).rem_euclid(turn);
    if clockwise {
        sweep -= turn;
    }
    if sweep.abs() < 1e-9 {
        sweep = if clockwise { -turn } else { turn };
    }
    let step = 2.0 * (1.0 - CHORD / r).clamp(-1.0, 1.0).acos();
    let count = (sweep.abs() / step).ceil().max(1.0) as usize;
    let on = |i: usize| {
        let (s, c) = (start + sweep * i as f64 / count as f64).sin_cos();
        Coord {
            x: middle.x + r * c,
            y: middle.y + r * s,
        }
    };
    (1..count).map(on).chain([to]).collect()
}

/// A line drawn with a round tool, or with equal ends a circle.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a small number of chords, at least 4"
)]
fn stroke(a: Coord, b: Coord, d: f64) -> Polygon {
    let r = d / 2.0;
    let half = (std::f64::consts::PI / (2.0 * (1.0 - CHORD / r).clamp(-1.0, 1.0).acos())).ceil();
    let half = half.max(4.0) as usize * 2;
    let along = (b.y - a.y).atan2(b.x - a.x);
    let mut points = vec![];
    for (middle, start) in [
        (b, along - std::f64::consts::FRAC_PI_2),
        (a, along + std::f64::consts::FRAC_PI_2),
    ] {
        for i in 0..=half {
            let (s, c) = (start + std::f64::consts::PI * i as f64 / half as f64).sin_cos();
            points.push(Coord {
                x: middle.x + r * c,
                y: middle.y + r * s,
            });
        }
    }
    Polygon::new(LineString(points), vec![])
}

fn flash(aperture: &Aperture, at: Coord) -> Result<Vec<Polygon>, Error> {
    let shift = |x: f64, y: f64| Coord {
        x: at.x + x,
        y: at.y + y,
    };
    match aperture {
        Aperture::Circle(c) if c.hole_diameter.is_none() => Ok(vec![stroke(at, at, c.diameter)]),
        Aperture::Rectangle(r) if r.hole_diameter.is_none() => {
            let (x, y) = (r.x / 2.0, r.y / 2.0);
            Ok(vec![Rect::new(shift(-x, -y), shift(x, y)).to_polygon()])
        }
        Aperture::Obround(r) if r.hole_diameter.is_none() => {
            let d = r.x.min(r.y);
            let (x, y) = ((r.x - d) / 2.0, (r.y - d) / 2.0);
            Ok(vec![stroke(shift(-x, -y), shift(x, y), d)])
        }
        // The macro of KiCad: the radius, then the middles of the four round corners.
        Aperture::Macro(name, Some(values)) if name == "RoundRect" => {
            let number = |v: &MacroDecimal| match v {
                MacroDecimal::Value(v) => Ok(*v),
                other @ (MacroDecimal::Variable(_) | MacroDecimal::Expression(_)) => {
                    Err(format!("RoundRect with {other:?}"))
                }
            };
            let values = values.iter().map(number).collect::<Result<Vec<f64>, _>>()?;
            let (Some(r), Some(places)) = (values.first(), values.get(1..9)) else {
                return Err("RoundRect without its four corners".into());
            };
            let (places, _) = places.as_chunks::<2>();
            let corners: Vec<Coord> = places.iter().map(|[x, y]| shift(*x, *y)).collect();
            let next = corners.iter().cycle().skip(1);
            let edges = corners.iter().zip(next);
            let mut shapes: Vec<Polygon> = edges.map(|(a, b)| stroke(*a, *b, 2.0 * r)).collect();
            let inside = Polygon::new(LineString(corners.clone()), vec![]);
            shapes.push(inside.orient(Direction::Default));
            Ok(shapes)
        }
        Aperture::Circle(_)
        | Aperture::Rectangle(_)
        | Aperture::Obround(_)
        | Aperture::Polygon(_)
        | Aperture::Macro(..) => Err(format!("aperture {aperture:?} is not supported").into()),
    }
}

/// One outline, four corners and four edges. With anything else in it `flash` would draw something wrong.
fn is_round_rect(m: &ApertureMacro) -> bool {
    let count = |f: fn(&MacroContent) -> bool| m.content.iter().filter(|c| f(c)).count();
    let corners = count(|c| matches!(c, MacroContent::Circle(_)));
    let edges = count(|c| matches!(c, MacroContent::VectorLine(_)));
    let outlines = count(|c| matches!(c, MacroContent::Outline(_)));
    let all = count(|c| !matches!(c, MacroContent::Comment(_)));
    m.name == "RoundRect" && (outlines, corners, edges, all) == (1, 4, 4, 9)
}

/// The shapes so far and those of the current polarity, which are joined only when it changes.
fn join(done: Option<&MultiPolygon>, dark: &[Polygon]) -> MultiPolygon {
    let new = unary_union(dark);
    done.map_or_else(|| new.clone(), |d| d.union(&new))
}

/// Ends the outline of a region, if it encloses anything.
fn close(region: &mut Vec<Coord>) -> Option<Polygon> {
    let points = std::mem::take(region);
    // One line from the outside to every hole: the winding sorts that out.
    let shape = Polygon::new(LineString(points), vec![]);
    (shape.exterior().0.len() > 3).then(|| shape.orient(Direction::Default))
}

/// What has been read of a layer, and the state of the reader.
struct Plot<'a> {
    apertures: &'a HashMap<i32, Aperture>,
    dark: Vec<Polygon>,
    clear: Vec<Polygon>,
    done: Option<MultiPolygon>,
    polarity: Polarity,
    at: Coord,
    tool: Option<&'a Aperture>,
    region: Option<Vec<Coord>>,
    narrowest: Option<f64>,
    mode: InterpolationMode,
}

impl<'a> Plot<'a> {
    fn new(apertures: &'a HashMap<i32, Aperture>) -> Self {
        Self {
            apertures,
            dark: vec![],
            clear: vec![],
            done: None,
            polarity: Polarity::Dark,
            at: Coord { x: 0.0, y: 0.0 },
            tool: None,
            region: None,
            narrowest: None,
            mode: InterpolationMode::Linear,
        }
    }

    fn command(&mut self, command: &Command) -> Result<(), Error> {
        let shapes = match command {
            Command::ExtendedCode(code) => {
                self.extended(code)?;
                vec![]
            }
            Command::FunctionCode(FunctionCode::GCode(code)) => self.gcode(code)?,
            Command::FunctionCode(FunctionCode::DCode(DCode::SelectAperture(code))) => {
                let found = self.apertures.get(code);
                self.tool = Some(found.ok_or_else(|| format!("no aperture D{code}"))?);
                vec![]
            }
            Command::FunctionCode(FunctionCode::DCode(DCode::Operation(operation))) => {
                self.operation(operation)?
            }
            Command::FunctionCode(FunctionCode::MCode(_)) => vec![],
        };
        match self.polarity {
            Polarity::Dark => self.dark.extend(shapes),
            Polarity::Clear => self.clear.extend(shapes),
        }
        Ok(())
    }

    fn extended(&mut self, code: &ExtendedCode) -> Result<(), Error> {
        match code {
            ExtendedCode::LoadPolarity(p) => self.turn(*p),
            ExtendedCode::CoordinateFormat(_)
            | ExtendedCode::Unit(_)
            | ExtendedCode::ApertureDefinition(_)
            | ExtendedCode::FileAttribute(_)
            | ExtendedCode::ObjectAttribute(_)
            | ExtendedCode::ApertureAttribute(_)
            | ExtendedCode::DeleteAttribute(_) => {}
            ExtendedCode::ApertureMacro(m) if is_round_rect(m) => {}
            other @ (ExtendedCode::ApertureMacro(_)
            | ExtendedCode::LoadMirroring(_)
            | ExtendedCode::LoadRotation(_)
            | ExtendedCode::LoadScaling(_)
            | ExtendedCode::StepAndRepeat(_)
            | ExtendedCode::ApertureBlock(_)
            | ExtendedCode::MirrorImage(_)
            | ExtendedCode::OffsetImage(_)
            | ExtendedCode::ScaleImage(_)
            | ExtendedCode::RotateImage(_)
            | ExtendedCode::ImagePolarity(_)
            | ExtendedCode::AxisSelect(_)
            | ExtendedCode::ImageName(_)) => {
                return Err(format!("{other:?} is not supported").into());
            }
        }
        Ok(())
    }

    /// Dark adds copper, clear takes it away again.
    fn turn(&mut self, polarity: Polarity) {
        if polarity != self.polarity && self.polarity == Polarity::Clear {
            let clear = unary_union(&self.clear);
            self.done = self.done.take().map(|d| d.difference(&clear));
            self.clear.clear();
        } else if polarity != self.polarity {
            self.done = Some(join(self.done.as_ref(), &self.dark));
            self.dark.clear();
        }
        self.polarity = polarity;
    }

    fn gcode(&mut self, code: &GCode) -> Result<Vec<Polygon>, Error> {
        let mut shapes = vec![];
        match code {
            GCode::RegionMode(true) => self.region = Some(vec![]),
            GCode::RegionMode(false) => {
                shapes.extend(self.region.as_mut().and_then(close));
                self.region = None;
            }
            GCode::InterpolationMode(new) => self.mode = *new,
            GCode::Comment(_) | GCode::QuadrantMode(QuadrantMode::Multi) => {}
            other @ (GCode::QuadrantMode(_)
            | GCode::Unit(_)
            | GCode::CoordinateMode(_)
            | GCode::SelectAperture) => {
                return Err(format!("{other:?} is not supported").into());
            }
        }
        Ok(shapes)
    }

    /// Where an operation goes. What it leaves out stays.
    fn target(&self, c: Option<&Coordinates>) -> Coord {
        let number = |n: Option<_>, old: f64| n.map_or(old, f64::from);
        c.map_or(self.at, |c| Coord {
            x: number(c.x, self.at.x),
            y: number(c.y, self.at.y),
        })
    }

    fn operation(&mut self, operation: &Operation) -> Result<Vec<Polygon>, Error> {
        let mut shapes = vec![];
        match operation {
            Operation::Move(c) => {
                self.at = self.target(c.as_ref());
                if let Some(points) = &mut self.region {
                    shapes.extend(close(points));
                    points.push(self.at);
                }
            }
            Operation::Interpolate(c, offset) => {
                let end = self.target(c.as_ref());
                let way = self.way(end, offset.as_ref())?;
                if let Some(points) = &mut self.region {
                    points.extend(way);
                } else if let Some(Aperture::Circle(c)) = self.tool {
                    let mut from = self.at;
                    for point in way {
                        shapes.push(stroke(from, point, c.diameter));
                        from = point;
                    }
                    let narrowest = self.narrowest.map_or(c.diameter, |n| n.min(c.diameter));
                    self.narrowest = Some(narrowest);
                } else {
                    let tool = self.tool;
                    return Err(format!("a line with {tool:?} is not supported").into());
                }
                self.at = end;
            }
            Operation::Flash(c) => {
                self.at = self.target(c.as_ref());
                let tool = self.tool.ok_or("a flash without an aperture")?;
                shapes.extend(flash(tool, self.at)?);
            }
        }
        Ok(shapes)
    }

    /// The points after the current one up to the end, along a line or an arc.
    fn way(&self, end: Coord, offset: Option<&CoordinateOffset>) -> Result<Vec<Coord>, Error> {
        match (self.mode, offset) {
            (InterpolationMode::Linear, None) => Ok(vec![end]),
            (InterpolationMode::Linear, _) => Err("a line with a middle".into()),
            (_, None) => Err("an arc without a middle".into()),
            (_, Some(o)) => {
                let middle = Coord {
                    x: self.at.x + o.x.map_or(0.0, f64::from),
                    y: self.at.y + o.y.map_or(0.0, f64::from),
                };
                let clockwise = self.mode == InterpolationMode::ClockwiseCircular;
                Ok(arc(self.at, end, middle, clockwise))
            }
        }
    }

    fn finish(self) -> Layer {
        let mut copper = join(self.done.as_ref(), &self.dark);
        if !self.clear.is_empty() {
            copper = copper.difference(&unary_union(&self.clear));
        }
        Layer {
            copper,
            narrowest: self.narrowest,
        }
    }
}

/// Everything that is not understood is an error: a check must not pass because of it.
fn layer(text: &[u8]) -> Result<Layer, Error> {
    let doc = gerber_parser::parse(BufReader::new(text)).map_err(|e| e.1.to_string())?;
    if let Some(e) = doc.errors().first() {
        return Err(format!("{e:?}").into());
    }
    if doc.units != Some(Unit::Millimeters) {
        return Err("a Gerber file that is not in mm".into());
    }
    let mut plot = Plot::new(&doc.apertures);
    for command in doc.commands() {
        plot.command(command)?;
    }
    Ok(plot.finish())
}

/// A hole, or a slot.
pub struct Drill {
    /// The path of the tool.
    pub path: Line,
    /// Diameter of the tool.
    pub d: f64,
}

impl Drill {
    fn middle(&self) -> Coord {
        let (a, b) = (self.path.start, self.path.end);
        Coord {
            x: f64::midpoint(a.x, b.x),
            y: f64::midpoint(a.y, b.y),
        }
    }
}

/// The holes and slots of an Excellon file as KiCad writes it.
fn drills(text: &str) -> Result<Vec<Drill>, Error> {
    let point = |s: &str| -> Option<Coord> {
        let (x, y) = s.strip_prefix('X')?.split_once('Y')?;
        Some(Coord {
            x: x.parse().ok()?,
            y: y.parse().ok()?,
        })
    };
    let (mut tools, mut tool, mut out) = (BTreeMap::new(), None, vec![]);
    if !text.lines().any(|l| l == "METRIC") {
        return Err("a drill file that is not in mm".into());
    }
    for line in text.lines().map(str::trim) {
        let known = [
            "M48", "FMAT,2", "METRIC", "%", "G90", "G05", "T0", "M30", "",
        ];
        if line.starts_with(';') || known.contains(&line) {
            continue;
        }
        // A slot has two ends, a hole stands for both.
        let mut ends = line.splitn(2, "G85");
        let first = ends.next().unwrap_or_default();
        let second = ends.next().unwrap_or(first);
        if let (Some(a), Some(b)) = (point(first), point(second)) {
            let d = tool.ok_or("a hole without a tool")?;
            out.push(Drill {
                path: Line::new(a, b),
                d,
            });
        } else if let Some((name, d)) = line.split_once('C').filter(|_| line.starts_with('T')) {
            tools.insert(name.to_owned(), d.parse::<f64>()?);
        } else {
            tool = Some(
                *tools
                    .get(line)
                    .ok_or_else(|| format!("drill file: {line:?}"))?,
            );
        }
    }
    Ok(out)
}

fn lines(p: &Polygon) -> impl Iterator<Item = Line> {
    std::iter::once(p.exterior())
        .chain(p.interiors())
        .flat_map(geo::LineString::lines)
}

fn apart(a: Rect, b: Rect) -> f64 {
    let x = (a.min().x - b.max().x).max(b.min().x - a.max().x).max(0.0);
    let y = (a.min().y - b.max().y).max(b.min().y - a.max().y).max(0.0);
    x.hypot(y)
}

/// A distance between two pieces of copper and where it is.
#[derive(Clone, Copy)]
struct Gap {
    distance: f64,
    at: Coord,
}

/// A line of an outline with the box around it.
struct Edge {
    line: Line,
    bounds: Rect,
}

/// The least distance of two pieces of copper and where it is, when they are closer than `most`. They do not touch, so
/// one of the two places is a corner.
fn gap(a: &Polygon, b: &Polygon, most: f64) -> Option<Gap> {
    let (box_a, box_b) = (a.bounding_rect()?, b.bounding_rect()?);
    let near = |p: &Polygon, other: Rect| -> Vec<Edge> {
        let with = lines(p).map(|line| Edge {
            line,
            bounds: line.bounding_rect(),
        });
        with.filter(|e| apart(e.bounds, other) < most).collect()
    };
    let (of_a, of_b) = (near(a, box_b), near(b, box_a));
    let mut best: Option<Gap> = None;
    for Edge { line: l, bounds } in &of_a {
        for Edge {
            line: m,
            bounds: other,
        } in &of_b
        {
            let limit = best.map_or(most, |b| b.distance);
            if apart(*bounds, *other) >= limit {
                continue;
            }
            for (corner, line) in [(l.start, m), (l.end, m), (m.start, l), (m.end, l)] {
                let distance = Euclidean.distance(&Point(corner), line);
                if distance < best.map_or(most, |b| b.distance) {
                    best = Some(Gap {
                        distance,
                        at: corner,
                    });
                }
            }
        }
    }
    best
}

struct Piece {
    layer: usize,
    shape: Polygon,
    /// The box around it.
    bounds: Rect,
}

/// Pieces of copper that belong together because of plated holes.
struct Pieces {
    all: Vec<Piece>,
    parent: Vec<usize>,
}

impl Pieces {
    fn root(&self, mut i: usize) -> usize {
        while let Some(&above) = self.parent.get(i).filter(|above| **above != i) {
            i = above;
        }
        i
    }

    /// Those that reach into a circle.
    fn at(&self, x: f64, y: f64, layer: usize, r: f64) -> Vec<usize> {
        let p = Point::new(x, y);
        let around = Rect::new((x - r, y - r), (x + r, y + r));
        let hit = |piece: &Piece| {
            piece.layer == layer
                && piece.bounds.intersects(&around)
                && Euclidean.distance(&p, &piece.shape) <= r
        };
        let all = self.all.iter().enumerate();
        all.filter(|(_, piece)| hit(piece))
            .map(|(i, _)| i)
            .collect()
    }
}

/// A net of which the copper is in several pieces.
struct Open<'a> {
    net: &'a str,
    pieces: usize,
}

/// Two nets whose copper is one.
struct Short<'a> {
    net: &'a str,
    other: &'a str,
}

impl std::fmt::Debug for Open<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { net, pieces } = self;
        f.debug_tuple("").field(net).field(pieces).finish()
    }
}

impl std::fmt::Debug for Short<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { net, other } = self;
        f.debug_tuple("").field(net).field(other).finish()
    }
}

/// What is wrong with the way the copper joins the pads.
struct Connections<'a> {
    missing: Vec<String>,
    open: Vec<Open<'a>>,
    shorts: Vec<Short<'a>>,
    /// Shared area with every keepout.
    kept_out: Vec<f64>,
}

impl Connections<'_> {
    fn verdict(&self) -> Result<(), String> {
        let Self {
            missing,
            open,
            shorts,
            kept_out,
        } = self;
        if missing.is_empty()
            && open.is_empty()
            && shorts.is_empty()
            && kept_out.iter().all(|a| *a < NOISE)
        {
            return Ok(());
        }
        Err(format!(
            "Gerber files: missing {missing:?}, nets in several pieces {open:?}, shorts {shorts:?}, copper in the keepouts {kept_out:?}"
        ))
    }
}

/// The outline is one closed line round the board of KiCad.
fn outline(board: &Board, text: &[u8]) -> Result<(), Error> {
    let Layer { copper, narrowest } = layer(text)?;
    let fault = |what: &str| Err(format!("{}: the outline {what}", board.name).into());
    let (Some(d), [line]) = (narrowest, &copper.0[..]) else {
        return fault("is not one line");
    };
    if line.interiors().len() != 1 {
        return fault("is not closed");
    }
    let bounds = line.bounding_rect().ok_or("an outline without a size")?;
    let Size {
        width: w,
        height: h,
    } = board.size();
    let (min, max) = (bounds.min(), bounds.max());
    let off = [
        min.x - 100.0,
        max.x - 100.0 - w,
        min.y + 100.0 + h,
        max.y + 100.0,
    ];
    let meant = [-d / 2.0, d / 2.0, -d / 2.0, d / 2.0];
    if off.iter().zip(meant).any(|(a, b)| (a - b).abs() > 0.01) {
        return fault("does not have the size of the board");
    }
    Ok(())
}

/// Every hole of KiCad is there once with its diameter, and no other one.
fn all_holes(name: Name, meant: &[Hole], drills: &[Drill]) -> Result<(), Error> {
    let mut left: Vec<&Drill> = drills.iter().collect();
    for Hole { x, y, d } in meant {
        let same = |h: &&Drill| {
            let Coord { x: u, y: v } = h.middle();
            (x - u).abs() < 0.02 && (y - v).abs() < 0.02 && (d - h.d).abs() < 0.02
        };
        let Some(i) = left.iter().position(same) else {
            return Err(format!("{name}: no hole of {d} mm at {x:.2}, {y:.2}").into());
        };
        left.swap_remove(i);
    }
    match left.first().map(|h| h.middle()) {
        None => Ok(()),
        Some(Coord { x, y }) => Err(format!("{name}: a hole too many at {x:.2}, {y:.2}").into()),
    }
}

/// What one side of the board looks like.
pub struct Face {
    pub copper: MultiPolygon,
    /// Openings of the solder mask.
    pub mask: MultiPolygon,
    pub silkscreen: MultiPolygon,
}

/// The board as the maker sees it: x 100, y -100 is its upper left corner.
pub struct Look {
    /// The middle of the line around it.
    pub outline: Polygon,
    pub top: Face,
    pub bottom: Face,
    pub holes: Vec<Drill>,
}

impl Look {
    pub fn read(name: Name, archive: &[u8]) -> Result<Self, Error> {
        let mut archive = zip::ZipArchive::new(Cursor::new(archive))?;
        let mut file = |ending: &str| -> Result<Vec<u8>, Error> {
            let mut data = vec![];
            let mut entry = archive.by_name(&format!("desk-{name}{ending}"))?;
            entry.read_to_end(&mut data)?;
            Ok(data)
        };
        let mut face = |copper, mask, silkscreen| -> Result<Face, Error> {
            Ok(Face {
                copper: layer(&file(copper)?)?.copper,
                mask: layer(&file(mask)?)?.copper,
                silkscreen: layer(&file(silkscreen)?)?.copper,
            })
        };
        let top = face(".GTL", ".GTS", ".GTO")?;
        let bottom = face(".GBL", ".GBS", ".GBO")?;
        let outline = closed_line(&file(".GKO")?)?;
        let mut holes = vec![];
        for kind in ["-PTH.drl", "-NPTH.drl"] {
            let text = String::from_utf8(file(kind)?)?;
            holes.extend(drills(&text)?);
        }
        Ok(Self {
            outline,
            top,
            bottom,
            holes,
        })
    }
}

/// The one closed line of an outline. KiCad may write its pieces in any order and direction.
fn closed_line(text: &[u8]) -> Result<Polygon, Error> {
    let doc = gerber_parser::parse(BufReader::new(text)).map_err(|e| e.1.to_string())?;
    let mut at = Coord { x: 0.0, y: 0.0 };
    let mut pieces = vec![];
    for command in doc.commands() {
        let Command::FunctionCode(FunctionCode::DCode(DCode::Operation(operation))) = command
        else {
            continue;
        };
        let (Operation::Move(to) | Operation::Interpolate(to, _) | Operation::Flash(to)) =
            operation;
        let to = to.as_ref().map_or(at, |c| Coord {
            x: c.x.map_or(at.x, f64::from),
            y: c.y.map_or(at.y, f64::from),
        });
        if matches!(operation, Operation::Interpolate(..)) {
            pieces.push((at, to));
        }
        at = to;
    }
    let (first, mut end) = pieces.pop().ok_or("an outline without a line")?;
    let mut points = vec![first, end];
    while !pieces.is_empty() {
        let next = pieces.iter().position(|p| p.0 == end || p.1 == end);
        let (a, b) = pieces.swap_remove(next.ok_or("the outline is not closed")?);
        end = if a == end { b } else { a };
        points.push(end);
    }
    if end != first || points.len() < 4 {
        return Err("the outline is not closed".into());
    }
    Ok(Polygon::new(LineString(points), vec![]))
}

/// The files of one board in its archive.
struct Archive {
    name: Name,
    zip: zip::ZipArchive<Cursor<Vec<u8>>>,
}

impl Archive {
    /// Exactly the files that the maker gets.
    fn open(board: &Board, archive: Vec<u8>) -> Result<Self, Error> {
        let name = board.name;
        let zip = zip::ZipArchive::new(Cursor::new(archive))?;
        let mut meant: Vec<String> = super::fab::endings(&board.inner)
            .iter()
            .map(|e| format!("desk-{name}.{}", e.jlc))
            .collect();
        meant.extend(["PTH", "NPTH"].map(|kind| format!("desk-{name}-{kind}.drl")));
        let there = zip.file_names().map(|n| Ok(n?.into_owned()));
        let mut there = there.collect::<Result<Vec<String>, Error>>()?;
        meant.sort();
        there.sort();
        if meant != there {
            return Err(format!("{name}: the archive has {there:?} instead of {meant:?}").into());
        }
        Ok(Self { name, zip })
    }

    fn file(&mut self, end: &str) -> Result<Vec<u8>, Error> {
        let mut out = vec![];
        let file = format!("desk-{}{end}", self.name);
        self.zip.by_name(&file)?.read_to_end(&mut out)?;
        Ok(out)
    }

    fn drills(&mut self, end: &str) -> Result<Vec<Drill>, Error> {
        drills(&String::from_utf8(self.file(end)?)?)
    }

    /// The print is not looked at, but a file that breaks off or is empty has no end.
    fn prints_end(&mut self) -> Result<(), Error> {
        for side in ["T", "B"] {
            let print = self.file(&format!(".G{side}O"))?;
            if !print.trim_ascii_end().ends_with(b"M02*") {
                let name = self.name;
                return Err(format!("{name} {side} print is not complete").into());
            }
        }
        Ok(())
    }

    /// The actual stencil, not just the pads of KiCad, against the whole of every hole and slot.
    fn paste_away_from(&mut self, holes: &[&Drill]) -> Result<(), Error> {
        let name = self.name;
        for side in ["T", "B"] {
            let paste = layer(&self.file(&format!(".G{side}P"))?)?.copper;
            let mask = layer(&self.file(&format!(".G{side}S"))?)?.copper;
            if paste.0.is_empty() {
                continue;
            }
            if paste.difference(&mask.buffer(0.001)).unsigned_area() > 1e-6 {
                return Err(format!("{name} {side} paste outside solder mask opening").into());
            }
            for drill in holes {
                let touches = |p: &Polygon| Euclidean.distance(&drill.path, p) <= drill.d / 2.0;
                if paste.iter().any(touches) {
                    let Coord { x, y } = drill.middle();
                    return Err(
                        format!("{name} {side} paste intersects the hole at {x}, {y}").into(),
                    );
                }
            }
        }
        Ok(())
    }
}

/// The pieces of one copper layer, and the narrowest track and smallest gap of it.
struct Measured {
    shapes: Vec<Piece>,
    narrowest: Option<f64>,
    least: Option<Gap>,
}

fn measure(index: usize, Layer { copper, narrowest }: Layer) -> Measured {
    let shapes: Vec<Piece> = copper
        .into_iter()
        .filter_map(|shape| {
            shape.bounding_rect().map(|bounds| Piece {
                layer: index,
                shape,
                bounds,
            })
        })
        .collect();
    let mut least: Option<Gap> = None;
    for (k, a) in shapes.iter().enumerate() {
        for b in shapes.iter().skip(k + 1) {
            let most = least.map_or(0.5, |l| l.distance);
            if apart(a.bounds, b.bounds) < most {
                least = gap(&a.shape, &b.shape, most).or(least);
            }
        }
    }
    Measured {
        shapes,
        narrowest,
        least,
    }
}

/// The least distance from the copper to the middle of a screw hole.
fn to_screws(board: &Board, shapes: &[Piece]) -> f64 {
    let (x0, y1) = (board.bounds.left, board.bounds.upper);
    let mut screw = f64::INFINITY;
    for Hole { x, y, .. } in &board.holes {
        let p = Point::new(x + 100.0 - x0, y - 100.0 - y1);
        for piece in shapes {
            screw = screw.min(Euclidean.distance(&p, &piece.shape));
        }
    }
    screw
}

/// The copper of all layers, checked for itself, with what was measured.
struct Copper {
    pieces: Vec<Piece>,
    layers: usize,
    said: Vec<String>,
}

fn copper(board: &Board, archive: &mut Archive) -> Result<Copper, Error> {
    let name = board.name;
    let mut endings = vec!["GTL", "GBL"];
    endings.extend(board.inner.iter().map(|l| l.ending()));
    let (x0, y1) = (board.bounds.left, board.bounds.upper);
    let (mut said, mut faults) = (vec![], vec![]);
    let mut pieces = vec![];
    for (i, ending) in endings.iter().enumerate() {
        let Measured {
            shapes,
            narrowest,
            least,
        } = measure(i, layer(&archive.file(&format!(".{ending}"))?)?);
        let track = narrowest.map_or_else(
            || "no track".to_owned(),
            |w| format!("narrowest track {w:.2}"),
        );
        let smallest = least.map_or_else(String::new, |Gap { distance: d, at }| {
            let (x, y) = (at.x - 100.0 + x0, at.y + 100.0 + y1);
            format!(", smallest gap {d:.3} at {x:.2}, {y:.2}")
        });
        let fine = board.limit - 0.002;
        if narrowest.is_some_and(|w| w < fine) || least.is_some_and(|l| l.distance < fine) {
            faults.push(format!(".{ending} finer than {} mm", board.limit));
        }
        let screw = to_screws(board, &shapes);
        said.push(format!(
            "{name} .{ending}: {track}{smallest}, copper to the middle of a screw hole {screw:.3}"
        ));
        if screw < board.near - 0.02 {
            faults.push(format!(".{ending} copper at a screw")); // arcs are drawn as chords
        }
        let areas = shapes
            .iter()
            .filter(|s| s.shape.unsigned_area() > 10.0)
            .count();
        if i > 1 && (narrowest.is_some() || areas != 1) {
            faults.push(format!(".{ending} is not one whole area"));
        }
        pieces.extend(shapes);
    }
    if !faults.is_empty() {
        return Err(format!("{}\n{name}: {}", said.join("\n"), faults.join(", ")).into());
    }
    Ok(Copper {
        pieces,
        layers: endings.len(),
        said,
    })
}

/// Joins what the plated holes connect through the layers.
fn plate(all: Vec<Piece>, layers: usize, plated: &[Drill]) -> Pieces {
    let parent = (0..all.len()).collect();
    let mut pieces = Pieces { all, parent };
    for hole in plated {
        let Coord { x, y } = hole.middle();
        let joined: Vec<usize> = (0..layers)
            .flat_map(|l| pieces.at(x, y, l, hole.d / 2.0 + 0.05))
            .collect();
        for [before, piece] in joined.array_windows() {
            let (from, to) = (pieces.root(*piece), pieces.root(*before));
            if let Some(above) = pieces.parent.get_mut(from) {
                *above = to;
            }
        }
    }
    pieces
}

/// A pad and the part it belongs to.
#[derive(Clone, Copy)]
struct Mounted<'a> {
    part: &'a Part,
    pad: &'a Pad,
}

/// Where the board of KiCad lies in the files.
#[derive(Clone, Copy)]
struct Alignment {
    /// Left edge of the board.
    x0: f64,
    dx: f64,
    dy: f64,
}

impl Alignment {
    /// From the coordinates of the module to those of the files.
    fn at(self, at: Coord) -> Coord {
        Coord {
            x: 100.0 + at.x - self.x0 + self.dx,
            y: at.y + self.dy,
        }
    }

    fn hole(self, x: f64, y: f64, d: f64) -> Hole {
        let at = self.at(Coord { x, y });
        Hole {
            x: at.x,
            y: at.y,
            d,
        }
    }
}

fn drill_of(kind: &Kind) -> Option<f64> {
    match *kind {
        Kind::Flat(_) => None,
        Kind::Round { drill, .. } => Some(drill),
        Kind::Slot { drill, .. } => Some(drill.width),
    }
}

/// The lower left corner of the box around these places.
fn lower_left(places: &[Coord]) -> Coord {
    let least = |f: fn(&Coord) -> f64| places.iter().map(f).fold(f64::INFINITY, f64::min);
    Coord {
        x: least(|p| p.x),
        y: least(|p| p.y),
    }
}

/// How far the files lie from the board of KiCad, from the largest holes: they and their pads share their middle.
fn align(board: &Board, pads: &[Mounted], plated: &[Drill], bare: &[Drill]) -> Alignment {
    let x0 = board.bounds.left;
    let across = |x: f64, y: f64| Coord {
        x: 100.0 + x - x0,
        y,
    };
    let largest = pads
        .iter()
        .filter_map(|m| drill_of(&m.pad.kind))
        .fold(0.0, f64::max);
    let mut ours: Vec<Coord> = pads
        .iter()
        .filter(|m| drill_of(&m.pad.kind) == Some(largest))
        .map(|m| across(m.pad.x, m.pad.y))
        .collect();
    let same = |d: &&Drill| (d.d - largest).abs() < 0.02;
    let mut theirs: Vec<Coord> = plated.iter().filter(same).map(Drill::middle).collect();
    if ours.is_empty() {
        ours.extend(board.holes.iter().map(|h| across(h.x, h.y))); // only the screw holes to go by
    }
    if theirs.is_empty() {
        theirs.extend(bare.iter().map(Drill::middle));
    }
    let (a, b) = (lower_left(&theirs), lower_left(&ours));
    Alignment {
        x0,
        dx: a.x - b.x,
        dy: a.y - b.y,
    }
}

/// The holes of the files are those of KiCad.
fn holes(
    board: &Board,
    pads: &[Mounted],
    place: Alignment,
    plated: &[Drill],
    bare: &[Drill],
) -> Result<(), Error> {
    let mut meant: Vec<_> = board
        .vias
        .iter()
        .map(|v| place.hole(v.x, v.y, v.d))
        .collect();
    for Mounted { pad: p, .. } in pads {
        meant.extend(match p.kind {
            Kind::Flat(_) => None,
            Kind::Round { drill, .. } => Some(place.hole(p.x, p.y, drill)),
            Kind::Slot { drill, .. } => Some(place.hole(p.x, p.y, drill.width.min(drill.height))),
        });
    }
    all_holes(board.name, &meant, plated)?;
    let meant: Vec<_> = board
        .bare
        .iter()
        .map(|h| place.hole(h.x, h.y, h.d))
        .collect();
    all_holes(board.name, &meant, bare)
}

/// Every net of KiCad is one piece of copper of its own.
fn nets<'a>(pieces: &Pieces, pads: &[Mounted<'a>], place: Alignment) -> Connections<'a> {
    let mut nets: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut missing = vec![];
    for &Mounted { part, pad } in pads {
        let label = format!("{}.{}", part.reference, pad.number);
        let at = place.at(Coord { x: pad.x, y: pad.y });
        let r = if pad.kind.through() {
            pad.kind.size().width / 2.0 - 0.05
        } else {
            0.1
        };
        let found = pieces.at(at.x, at.y, usize::from(!part.front), r);
        match (found.first(), &pad.net) {
            (None, _) => missing.push(label),
            (Some(i), Some(net)) => {
                let (root, of) = (pieces.root(*i), nets.entry(net).or_default());
                if !of.contains(&root) {
                    of.push(root);
                }
            }
            _ => {}
        }
    }
    let mut owner: BTreeMap<usize, &str> = BTreeMap::new();
    let mut shorts = vec![];
    for (net, of) in &nets {
        for i in of {
            if let Some(other) = owner.insert(*i, net) {
                shorts.push(Short { net, other });
            }
        }
    }
    let open = nets
        .iter()
        .filter(|n| n.1.len() > 1)
        .map(|(net, of)| Open {
            net,
            pieces: of.len(),
        })
        .collect();
    Connections {
        missing,
        open,
        shorts,
        kept_out: vec![],
    }
}

/// The area that each keepout shares with the copper of its side.
fn kept_out(board: &Board, pieces: &Pieces, place: Alignment) -> Vec<f64> {
    // The keepout in the precision of the Gerber files: rounding the area that it shares with the copper instead would
    // hide a track that cuts across a corner.
    let micro = |v: f64| (v * 1e6).round() / 1e6;
    let shared = |Keepout { outline, front }: &Keepout| {
        let points = outline.iter().map(|p| {
            let at = place.at(*p);
            Coord {
                x: micro(at.x),
                y: micro(at.y),
            }
        });
        let zone = Polygon::new(points.collect(), vec![]).orient(Direction::Default);
        let on = pieces.all.iter().filter(|p| p.layer == usize::from(!front));
        on.map(|p| p.shape.intersection(&zone).unsigned_area())
            .sum()
    };
    board.keep.iter().map(shared).collect()
}

/// Reads the archive and says what it measured, or what is wrong.
pub fn check(board: &Board, archive: Vec<u8>) -> Result<String, Error> {
    let name = board.name;
    let mut archive = Archive::open(board, archive)?;
    let plated = archive.drills("-PTH.drl")?;
    let bare = archive.drills("-NPTH.drl")?;

    outline(board, &archive.file(".GKO")?)?;
    archive.prints_end()?;
    archive.paste_away_from(&plated.iter().chain(&bare).collect::<Vec<_>>())?;
    let Copper {
        pieces,
        layers,
        mut said,
    } = copper(board, &mut archive)?;
    let pieces = plate(pieces, layers, &plated);

    let pads: Vec<_> = board
        .parts
        .iter()
        .flat_map(|part| part.pads.iter().map(move |pad| Mounted { part, pad }))
        .collect();
    let place = align(board, &pads, &plated, &bare);
    holes(board, &pads, place, &plated, &bare)?;

    let mut connections = nets(&pieces, &pads, place);
    connections.kept_out = kept_out(board, &pieces, place);
    connections.verdict()?;
    said.push(format!(
        "{name}: {} pads and {} holes, every net in one piece, no shorts, nothing in the {} keepouts",
        pads.len(),
        plated.len(),
        connections.kept_out.len()
    ));
    Ok(said.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boards::kicad;

    #[test]
    fn an_arc_turns_the_way_it_is_told() {
        let p = |x: f64, y: f64| Coord { x, y };
        let (a, b, middle) = (p(1.0, 0.0), p(0.0, 1.0), p(0.0, 0.0));
        let length = |way: &[Coord]| {
            let all = [&[a], way].concat();
            let sides = all
                .windows(2)
                .map(|w| (w[0].x - w[1].x).hypot(w[0].y - w[1].y));
            sides.sum::<f64>()
        };
        let quarter = std::f64::consts::FRAC_PI_2;
        for (end, clockwise, quarters) in [(b, false, 1.0), (b, true, 3.0), (a, true, 4.0)] {
            let way = arc(a, end, middle, clockwise);
            assert_eq!(way.last(), Some(&end));
            assert!((length(&way) - quarters * quarter).abs() < 0.02);
        }
    }

    #[test]
    fn a_fault_counts_even_below_the_precision_of_the_text() {
        let good = || Connections {
            missing: vec![],
            open: vec![],
            shorts: vec![],
            kept_out: vec![0.0, 1e-7],
        };
        assert!(good().verdict().is_ok());
        let mut bad = good();
        bad.missing.push("J1.1".into());
        assert!(bad.verdict().is_err());
        let mut bad = good();
        bad.open.push(Open {
            net: "GND",
            pieces: 2,
        });
        assert!(bad.verdict().unwrap_err().contains(r#"[("GND", 2)]"#));
        let mut bad = good();
        bad.shorts.push(Short {
            net: "GND",
            other: "VCC",
        });
        assert!(bad.verdict().unwrap_err().contains(r#"[("GND", "VCC")]"#));
        let mut bad = good();
        bad.kept_out.push(0.000_857_864);
        assert!(bad.verdict().is_err());
    }

    fn saved(name: Name) -> (Board, Vec<u8>) {
        let archive = kicad::pcb().join(format!("gerber/desk-{name}.zip"));
        (Board::read(name).unwrap(), std::fs::read(archive).unwrap())
    }

    /// The archive with one file changed.
    fn with(archive: &[u8], end: &str, change: impl Fn(String) -> String) -> Vec<u8> {
        use std::io::Write;
        let mut old = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
        let mut new = zip::ZipWriter::new(Cursor::new(vec![]));
        for i in 0..old.len() {
            let mut entry = old.by_index(i).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut text = std::io::read_to_string(&mut entry).unwrap();
            if name.ends_with(end) {
                let changed = change(text.clone());
                assert_ne!(changed, text);
                text = changed;
            }
            new.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            new.write_all(text.as_bytes()).unwrap();
        }
        new.finish().unwrap().into_inner()
    }

    #[test]
    fn the_saved_files_pass_and_spoiled_ones_do_not() {
        let (board, archive) = saved(Name::Lid);
        check(&board, archive.clone()).unwrap();
        // A line across the whole board joins nets. The file has 6 decimals, x 100 is its left edge.
        let line =
            "%ADD99C,0.300000*%\nD99*\nX100500000Y-115850000D02*\nX176500000Y-115850000D01*\nM02*";
        let short = with(&archive, ".GTL", |t| t.replace("M02*", line));
        assert!(check(&board, short).is_err());
        // The first hole is gone.
        let hole = with(&archive, "-PTH.drl", |t| {
            let first = t.lines().find(|l| l.starts_with('X')).unwrap().to_owned();
            t.replacen(&format!("{first}\n"), "", 1)
        });
        assert!(check(&board, hole).is_err());
        // A screw hole is gone, or as small as a via.
        let screw = with(&archive, "-NPTH.drl", |t| t.replace("X125.0Y-117.8\n", ""));
        assert!(check(&board, screw).is_err());
        let small = with(&archive, "-NPTH.drl", |t| t.replace("T1C2.400", "T1C0.300"));
        assert!(check(&board, small).is_err());
        // Files that are empty or whose outline is open or too large.
        for end in [".GKO", ".GTO", ".GBO", ".GTL", ".GBS", "-NPTH.drl"] {
            assert!(
                check(&board, with(&archive, end, |_| String::new())).is_err(),
                "{end}"
            );
        }
        let open = with(&archive, ".GKO", |t| t.replacen("D01*", "D02*", 1));
        assert!(check(&board, open).is_err());
        let large = with(&archive, ".GKO", |t| t.replace("X177000000", "X178000000"));
        assert!(check(&board, large).is_err());
        // Something that this reader does not know.
        let macros = with(&archive, ".GBL", |t| t.replace("G01*", "G02*"));
        assert!(check(&board, macros).is_err());
    }
}
