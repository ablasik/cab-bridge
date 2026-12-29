//! Reads the files for the maker back, without KiCad: every net in one piece, no two nets joined, tracks and gaps as
//! wide as the project asks for, no copper at a screw or in a keepout, solder paste away from holes.

use std::collections::BTreeMap;
use std::io::{BufReader, Cursor, Read};

use geo::algorithm::orient::Direction;
use geo::{
    Area, BooleanOps, BoundingRect, Buffer, Coord, Distance, Euclidean, Intersects, Line,
    LineString, MultiPolygon, Orient, Point, Polygon, Rect, unary_union,
};
use gerber_parser::gerber_types::{
    Aperture, ApertureMacro, Command, Coordinates, DCode, ExtendedCode, FunctionCode, GCode,
    InterpolationMode, MacroContent, MacroDecimal, Operation, Polarity, Unit,
};

use super::kicad::{Board, Hole, Keepout, Kind, Name};
use crate::Error;

/// Arcs become chords that are this far off at the most, in mm.
const CHORD: f64 = 0.002;

/// Shared area in mm² that is only the grid of the polygon library, which is about 1e-7 mm fine. A track that cuts across
/// a corner had 9e-4.
const NOISE: f64 = 1e-5;

struct Layer {
    copper: MultiPolygon,
    /// Width of the narrowest track.
    narrowest: Option<f64>,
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
                other => Err(format!("RoundRect with {other:?}")),
            };
            let values = values.iter().map(number).collect::<Result<Vec<f64>, _>>()?;
            let (Some(r), Some(places)) = (values.first(), values.get(1..9)) else {
                return Err("RoundRect without its four corners".into());
            };
            let corners: Vec<Coord> = places.chunks(2).map(|c| shift(c[0], c[1])).collect();
            let edge = |i: usize| stroke(corners[i], corners[(i + 1) % 4], 2.0 * r);
            let mut shapes: Vec<Polygon> = (0..4).map(edge).collect();
            let inside = Polygon::new(LineString(corners.clone()), vec![]);
            shapes.push(inside.orient(Direction::Default));
            Ok(shapes)
        }
        _ => Err(format!("aperture {aperture:?} is not supported").into()),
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

/// Everything that is not understood is an error: a check must not pass because of it.
fn layer(text: &[u8]) -> Result<Layer, Error> {
    let doc = gerber_parser::parse(BufReader::new(text)).map_err(|e| e.1.to_string())?;
    if let Some(e) = doc.errors().first() {
        return Err(format!("{e:?}").into());
    }
    if doc.units != Some(Unit::Millimeters) {
        return Err("a Gerber file that is not in mm".into());
    }
    let (mut dark, mut done) = (vec![], None::<MultiPolygon>);
    let mut clear = vec![];
    let mut polarity = Polarity::Dark;
    let (mut at, mut tool) = (Coord { x: 0.0, y: 0.0 }, None);
    let mut region: Option<Vec<Coord>> = None;
    let mut narrowest: Option<f64> = None;

    let join = |done: &Option<MultiPolygon>, dark: &[Polygon]| {
        let new = unary_union(dark);
        done.as_ref().map_or(new.clone(), |d| d.union(&new))
    };
    for command in doc.commands() {
        let mut shapes = vec![];
        let to = |c: &Option<Coordinates>| {
            let number = |n: Option<_>, old: f64| n.map_or(old, f64::from);
            c.as_ref().map_or(at, |c| Coord {
                x: number(c.x, at.x),
                y: number(c.y, at.y),
            })
        };
        let close = |region: &mut Vec<Coord>| {
            let points = std::mem::take(region);
            // One line from the outside to every hole: the winding sorts that out.
            let shape = Polygon::new(LineString(points), vec![]);
            (shape.exterior().0.len() > 3).then(|| shape.orient(Direction::Default))
        };
        match command {
            Command::ExtendedCode(code) => match code {
                ExtendedCode::LoadPolarity(p) => {
                    if *p != polarity && polarity == Polarity::Clear {
                        done = done.map(|d| d.difference(&unary_union(&clear)));
                        clear.clear();
                    } else if *p != polarity {
                        done = Some(join(&done, &dark));
                        dark.clear();
                    }
                    polarity = *p;
                }
                ExtendedCode::CoordinateFormat(_)
                | ExtendedCode::Unit(_)
                | ExtendedCode::ApertureDefinition(_)
                | ExtendedCode::FileAttribute(_)
                | ExtendedCode::ObjectAttribute(_)
                | ExtendedCode::ApertureAttribute(_)
                | ExtendedCode::DeleteAttribute(_) => {}
                ExtendedCode::ApertureMacro(m) if is_round_rect(m) => {}
                other => return Err(format!("{other:?} is not supported").into()),
            },
            Command::FunctionCode(FunctionCode::GCode(code)) => match code {
                GCode::RegionMode(true) => region = Some(vec![]),
                GCode::RegionMode(false) => {
                    shapes.extend(region.as_mut().and_then(close));
                    region = None;
                }
                GCode::Comment(_) | GCode::InterpolationMode(InterpolationMode::Linear) => {}
                other => return Err(format!("{other:?} is not supported").into()),
            },
            Command::FunctionCode(FunctionCode::DCode(DCode::SelectAperture(code))) => {
                let found = doc.apertures.get(code);
                tool = Some(found.ok_or_else(|| format!("no aperture D{code}"))?);
            }
            Command::FunctionCode(FunctionCode::DCode(DCode::Operation(operation))) => {
                match operation {
                    Operation::Move(c) => {
                        at = to(c);
                        if let Some(points) = &mut region {
                            shapes.extend(close(points));
                            points.push(at);
                        }
                    }
                    Operation::Interpolate(c, offset) => {
                        if offset.is_some() {
                            return Err("arcs are not supported".into());
                        }
                        let end = to(c);
                        if let Some(points) = &mut region {
                            points.push(end);
                        } else if let Some(Aperture::Circle(c)) = tool {
                            shapes.push(stroke(at, end, c.diameter));
                            narrowest = Some(narrowest.map_or(c.diameter, |n| n.min(c.diameter)));
                        } else {
                            return Err(format!("a line with {tool:?} is not supported").into());
                        }
                        at = end;
                    }
                    Operation::Flash(c) => {
                        at = to(c);
                        shapes.extend(flash(tool.ok_or("a flash without an aperture")?, at)?);
                    }
                }
            }
            Command::FunctionCode(FunctionCode::MCode(_)) => {}
        }
        match polarity {
            Polarity::Dark => dark.extend(shapes),
            Polarity::Clear => clear.extend(shapes),
        }
    }
    let mut copper = join(&done, &dark);
    if !clear.is_empty() {
        copper = copper.difference(&unary_union(&clear));
    }
    Ok(Layer { copper, narrowest })
}

struct Drill {
    path: Line,
    d: f64,
}

impl Drill {
    fn middle(&self) -> (f64, f64) {
        let (a, b) = (self.path.start, self.path.end);
        ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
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
        let place = line.split_once("G85").unwrap_or((line, line));
        if let (Some(a), Some(b)) = (point(place.0), point(place.1)) {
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
        .flat_map(|r| r.lines())
}

fn apart(a: Rect, b: Rect) -> f64 {
    let x = (a.min().x - b.max().x).max(b.min().x - a.max().x).max(0.0);
    let y = (a.min().y - b.max().y).max(b.min().y - a.max().y).max(0.0);
    x.hypot(y)
}

/// The least distance of two pieces of copper and where it is, when they are closer than `most`. They do not touch, so
/// one of the two places is a corner.
fn gap(a: &Polygon, b: &Polygon, most: f64) -> Option<(f64, Coord)> {
    let (box_a, box_b) = (a.bounding_rect()?, b.bounding_rect()?);
    let near = |p: &Polygon, other: Rect| -> Vec<(Line, Rect)> {
        let with = lines(p).map(|l| (l, l.bounding_rect()));
        with.filter(|l| apart(l.1, other) < most).collect()
    };
    let (of_a, of_b) = (near(a, box_b), near(b, box_a));
    let mut best: Option<(f64, Coord)> = None;
    for (l, bounds) in &of_a {
        for (m, other) in &of_b {
            let limit = best.map_or(most, |b| b.0);
            if apart(*bounds, *other) >= limit {
                continue;
            }
            let corners = [(l.start, *m), (l.end, *m), (m.start, *l), (m.end, *l)];
            for (corner, line) in corners {
                let d = Euclidean.distance(&Point(corner), &line);
                if d < best.map_or(most, |b| b.0) {
                    best = Some((d, corner));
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
        while self.parent[i] != i {
            i = self.parent[i];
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

fn connections(
    missing: &[String],
    open: &[(&str, usize)],
    shorts: &[(&str, &str)],
    kept_out: &[f64],
) -> Result<(), String> {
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
    let (w, h) = board.size();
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
            let (u, v) = h.middle();
            (x - u).abs() < 0.02 && (y - v).abs() < 0.02 && (d - h.d).abs() < 0.02
        };
        let Some(i) = left.iter().position(same) else {
            return Err(format!("{name}: no hole of {d} mm at {x:.2}, {y:.2}").into());
        };
        left.swap_remove(i);
    }
    match left.first().map(|h| h.middle()) {
        None => Ok(()),
        Some((x, y)) => Err(format!("{name}: a hole too many at {x:.2}, {y:.2}").into()),
    }
}

/// Reads the archive and says what it measured, or what is wrong.
pub fn check(board: &Board, archive: Vec<u8>) -> Result<String, Error> {
    let name = board.name;
    let mut archive = zip::ZipArchive::new(Cursor::new(archive))?;
    let mut meant: Vec<String> = super::fab::endings(&board.inner)
        .iter()
        .map(|e| format!("desk-{name}.{}", e.1))
        .collect();
    meant.extend(["PTH", "NPTH"].map(|kind| format!("desk-{name}-{kind}.drl")));
    let there = archive.file_names().map(|n| Ok(n?.into_owned()));
    let mut there = there.collect::<Result<Vec<String>, Error>>()?;
    meant.sort();
    there.sort();
    if meant != there {
        return Err(format!("{name}: the archive has {there:?} instead of {meant:?}").into());
    }
    let mut file = |end: &str| -> Result<Vec<u8>, Error> {
        let mut out = vec![];
        archive
            .by_name(&format!("desk-{name}{end}"))?
            .read_to_end(&mut out)?;
        Ok(out)
    };
    let holes = |text: Vec<u8>| drills(&String::from_utf8(text)?);
    let plated = holes(file("-PTH.drl")?)?;
    let bare = holes(file("-NPTH.drl")?)?;

    outline(board, &file(".GKO")?)?;
    for side in ["T", "B"] {
        // The print is not looked at, but a file that breaks off or is empty has no end.
        if !file(&format!(".G{side}O"))?
            .trim_ascii_end()
            .ends_with(b"M02*")
        {
            return Err(format!("{name} {side} print is not complete").into());
        }
    }

    // The actual stencil, not just the pads of KiCad, against the whole of every hole and slot.
    for side in ["T", "B"] {
        let paste = layer(&file(&format!(".G{side}P"))?)?.copper;
        let mask = layer(&file(&format!(".G{side}S"))?)?.copper;
        if paste.0.is_empty() {
            continue;
        }
        if paste.difference(&mask.buffer(0.001)).unsigned_area() > 1e-6 {
            return Err(format!("{name} {side} paste outside solder mask opening").into());
        }
        for drill in plated.iter().chain(&bare) {
            let touches = |p: &Polygon| Euclidean.distance(&drill.path, p) <= drill.d / 2.0;
            if paste.iter().any(touches) {
                let (x, y) = drill.middle();
                return Err(format!("{name} {side} paste intersects the hole at {x}, {y}").into());
            }
        }
    }

    let mut endings = vec!["GTL", "GBL"];
    endings.extend(board.inner.iter().map(|l| l.ending()));
    let (x0, y1) = (board.bounds.left, board.bounds.upper);
    let (mut said, mut faults) = (vec![], vec![]);
    let mut pieces = Pieces {
        all: vec![],
        parent: vec![],
    };
    for (i, ending) in endings.iter().enumerate() {
        let Layer { copper, narrowest } = layer(&file(&format!(".{ending}"))?)?;
        let shapes: Vec<(Polygon, Rect)> = copper
            .into_iter()
            .filter_map(|p| p.bounding_rect().map(|b| (p, b)))
            .collect();
        let mut least: Option<(f64, Coord)> = None;
        for (k, (a, box_a)) in shapes.iter().enumerate() {
            for (b, box_b) in &shapes[k + 1..] {
                let most = least.map_or(0.5, |l| l.0);
                if apart(*box_a, *box_b) < most {
                    least = gap(a, b, most).or(least);
                }
            }
        }
        let mut text = format!("{name} .{ending}: ");
        text += &narrowest.map_or("no track".into(), |w| format!("narrowest track {w:.2}"));
        if let Some((d, at)) = least {
            let (x, y) = (at.x - 100.0 + x0, at.y + 100.0 + y1);
            text += &format!(", smallest gap {d:.3} at {x:.2}, {y:.2}");
        }
        let fine = board.limit - 0.002;
        if narrowest.is_some_and(|w| w < fine) || least.is_some_and(|l| l.0 < fine) {
            faults.push(format!(".{ending} finer than {} mm", board.limit));
        }
        let mut screw = f64::INFINITY;
        for Hole { x, y, .. } in &board.holes {
            let p = Point::new(x + 100.0 - x0, y - 100.0 - y1);
            for (shape, _) in &shapes {
                screw = screw.min(Euclidean.distance(&p, shape));
            }
        }
        text += &format!(", copper to the middle of a screw hole {screw:.3}");
        said.push(text);
        if screw < board.near - 0.02 {
            faults.push(format!(".{ending} copper at a screw")); // arcs are drawn as chords
        }
        let areas = shapes.iter().filter(|s| s.0.unsigned_area() > 10.0).count();
        if i > 1 && (narrowest.is_some() || areas != 1) {
            faults.push(format!(".{ending} is not one whole area"));
        }
        pieces
            .all
            .extend(shapes.into_iter().map(|(shape, bounds)| Piece {
                layer: i,
                shape,
                bounds,
            }));
    }
    if !faults.is_empty() {
        return Err(format!("{}\n{name}: {}", said.join("\n"), faults.join(", ")).into());
    }

    pieces.parent = (0..pieces.all.len()).collect();
    for hole in &plated {
        let (x, y) = hole.middle();
        let joined: Vec<usize> = (0..endings.len())
            .flat_map(|l| pieces.at(x, y, l, hole.d / 2.0 + 0.05))
            .collect();
        for pair in joined.windows(2) {
            let (a, b) = (pieces.root(pair[1]), pieces.root(pair[0]));
            pieces.parent[a] = b;
        }
    }

    // How far the files lie from the board of KiCad, from the largest holes: they and their pads share their middle.
    let drill = |k: &Kind| match *k {
        Kind::Flat(..) => None,
        Kind::Round(d, _) | Kind::Slot([d, ..]) => Some(d),
    };
    let across = |x: f64| 100.0 + x - x0;
    let pads: Vec<_> = board
        .parts
        .iter()
        .flat_map(|p| p.pads.iter().map(move |pad| (p, pad)))
        .collect();
    let largest = pads
        .iter()
        .filter_map(|p| drill(&p.1.kind))
        .fold(0.0, f64::max);
    let mut ours: Vec<(f64, f64)> = vec![];
    for (_, p) in pads.iter().filter(|p| drill(&p.1.kind) == Some(largest)) {
        ours.push((across(p.x), p.y));
    }
    let mut theirs: Vec<(f64, f64)> = vec![];
    let same = |d: &&Drill| (d.d - largest).abs() < 0.02;
    theirs.extend(plated.iter().filter(same).map(Drill::middle));
    if ours.is_empty() {
        ours.extend(board.holes.iter().map(|h| (across(h.x), h.y))); // only the screw holes to go by
    }
    if theirs.is_empty() {
        theirs.extend(bare.iter().map(Drill::middle));
    }
    let least = |v: &[(f64, f64)]| {
        let least = |f: fn(&(f64, f64)) -> f64| v.iter().map(f).fold(f64::INFINITY, f64::min);
        (least(|p| p.0), least(|p| p.1))
    };
    let (a, b) = (least(&theirs), least(&ours));
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);

    let here = |x: f64, y: f64, d: f64| Hole {
        x: across(x) + dx,
        y: y + dy,
        d,
    };
    let mut meant: Vec<_> = board.vias.iter().map(|v| here(v.x, v.y, v.d)).collect();
    for (_, p) in &pads {
        meant.extend(match p.kind {
            Kind::Flat(..) => None,
            Kind::Round(d, _) => Some(here(p.x, p.y, d)),
            Kind::Slot([w, h, ..]) => Some(here(p.x, p.y, w.min(h))),
        });
    }
    all_holes(name, &meant, &plated)?;
    let meant: Vec<_> = board.bare.iter().map(|h| here(h.x, h.y, h.d)).collect();
    all_holes(name, &meant, &bare)?;

    let mut nets: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut missing = vec![];
    for (part, pad) in &pads {
        let label = format!("{}.{}", part.reference, pad.number);
        let (x, y) = (across(pad.x) + dx, pad.y + dy);
        let r = if pad.kind.through() {
            pad.kind.size().0 / 2.0 - 0.05
        } else {
            0.1
        };
        let found = pieces.at(x, y, usize::from(!part.front), r);
        match (found.first(), &pad.net) {
            (None, _) => missing.push(label.clone()),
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
                shorts.push((*net, other));
            }
        }
    }
    let open: Vec<_> = nets
        .iter()
        .filter(|n| n.1.len() > 1)
        .map(|(n, of)| (*n, of.len()))
        .collect();

    // The keepout in the precision of the Gerber files: rounding the area that it shares with the copper instead would
    // hide a track that cuts across a corner.
    let micro = |v: f64| (v * 1e6).round() / 1e6;
    let mut kept_out = vec![];
    for Keepout { outline, side } in &board.keep {
        let points = outline
            .iter()
            .map(|(x, y)| (micro(across(*x) + dx), micro(y + dy)));
        let zone = Polygon::new(points.collect(), vec![]).orient(Direction::Default);
        let on = pieces
            .all
            .iter()
            .filter(|p| p.layer == usize::from(side != "F"));
        kept_out.push(
            on.map(|p| p.shape.intersection(&zone).unsigned_area())
                .sum(),
        );
    }
    connections(&missing, &open, &shorts, &kept_out)?;
    said.push(format!(
        "{name}: {} pads and {} holes, every net in one piece, no shorts, nothing in the {} keepouts",
        pads.len(),
        plated.len(),
        kept_out.len()
    ));
    Ok(said.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boards::kicad;

    #[test]
    fn a_fault_counts_even_below_the_precision_of_the_text() {
        assert!(connections(&[], &[], &[], &[0.0, 1e-7]).is_ok());
        assert!(connections(&["J1.1".into()], &[], &[], &[]).is_err());
        assert!(connections(&[], &[("GND", 2)], &[], &[]).is_err());
        assert!(connections(&[], &[], &[("GND", "VCC")], &[]).is_err());
        assert!(connections(&[], &[], &[], &[0.0, 0.000857864]).is_err());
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
