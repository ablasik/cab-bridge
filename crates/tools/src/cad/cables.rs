//! The cables of the desk as solids: single wires in a sleeve, or a flat ribbon with its sockets. The ends follow the
//! plugs of the KiCad projects, the way between them is set in cad/input/cables.json. Writes cad/build/cable_*.step and
//! the lengths into cad/lengths.json.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize as _};
use serde_json::{Value, json};

use super::board_parts;
use super::frame::{Frame, V3, add, times};
use super::input::Inputs;
use super::solidcraft::{SolidCraft, field, list, platform, word};
use super::way::{Across, Directions, Piece, Way, across, dot, minus, unit};
use crate::boards::{Board, Cable as Wiring, End as Far, Name, Plug, parallel};
use crate::{Done, Error};

// ---------------------------------------------------------------- the file

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    /// Diameter of a single wire.
    wire: f64,
    /// #rrggbb by their names. Every ribbon uses "red" and "grey" for its wires, "socket" for its sockets.
    colors: BTreeMap<String, String>,
    ribbon: Section,
    socket: SocketShape,
    cables: Vec<Entry>,
}

/// The cross section of a ribbon: round wires joined by thin webs. All in mm.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Section {
    /// From wire to wire.
    pitch: f64,
    /// Diameter of a wire with its insulation.
    wire: f64,
    /// Thickness of the webs, and of the bend where the ribbon is folded.
    web: f64,
    bend: f64,
    /// Between the middles of two layers at the fold.
    layers: f64,
}

/// A ribbon socket on its header: heights from the board, lower and upper end.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SocketShape {
    /// From contact to contact, two rows.
    pitch: f64,
    /// Both ends together are so much longer than the contacts.
    longer: f64,
    width: f64,
    body: [f64; 2],
    /// Holds the ribbon.
    cover: [f64; 2],
    /// Thickness of the two posts at the ends. They reach from the body to the top.
    posts: f64,
    /// The strain relief over the folded ribbon.
    relief: [f64; 2],
}

impl Section {
    /// From the middle of the ribbon to a little beyond its edge.
    fn half(&self, wires: usize) -> f64 {
        wires as f64 * self.pitch / 2.0 + 1.0
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
#[expect(clippy::large_enum_variant, reason = "there are nine")]
enum Entry {
    Wires(Wires),
    Ribbon(Flat),
    Mirror(Mirror),
}

/// Single wires in a sleeve.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Wires {
    name: String,
    /// From contact 1 on.
    colors: Vec<String>,
    sleeve: f64,
    /// Length of the open wires at both ends.
    open: [f64; 2],
    from: Tip,
    to: Tip,
    way: Vec<Point>,
    radii: Vec<f64>,
    #[serde(default)]
    solids: Vec<Solid>,
}

/// The contacts at one end: those of a plug on a board, or a row of its own.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Tip {
    plug: Option<OnBoard>,
    row: Option<Row>,
    /// Out of the plug.
    out: V3,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct OnBoard {
    board: String,
    reference: String,
    /// Of the contacts above the front of the board.
    height: f64,
    /// Coordinates that do not come from the board.
    #[serde(default)]
    fixed: [Option<f64>; 3],
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Row {
    /// What the wires lead to.
    part: String,
    middle: V3,
    step: V3,
    /// In steps from the middle. Without them the contacts stand evenly about it.
    places: Option<Vec<f64>>,
    #[serde(default)]
    lean: f64,
}

/// Something at the end of a cable: blocks joined into one body, with a hole.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Solid {
    name: String,
    color: String,
    boxes: Vec<[V3; 2]>,
    hole: Option<Hole>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Hole {
    base: V3,
    axis: V3,
    radius: f64,
    height: f64,
}

/// A ribbon with one fold.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Flat {
    name: String,
    wires: usize,
    from: Seat,
    to: Seat,
    /// To the fold, and from there.
    first: Vec<Point>,
    first_radii: Vec<f64>,
    fold: Point,
    second: Vec<Point>,
    second_radii: Vec<f64>,
    /// From wire 1 to the last one at the start.
    wide: V3,
    /// Where the second layer lies.
    side: V3,
}

/// A socket on its header.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Seat {
    board: String,
    reference: String,
    #[serde(default)]
    back: bool,
    /// Along the ribbon as it leaves.
    along: V3,
    relief: bool,
}

/// The same cable seen in a mirror.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Mirror {
    name: String,
    of: String,
    x: f64,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Side {
    Start,
    End,
}

/// A number, or the end whose coordinate is taken.
#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(untagged, expecting = "expected a number, \"start\" or \"end\"")]
enum Coordinate {
    Number(f64),
    Of(Side),
}

#[derive(Deserialize, JsonSchema)]
#[serde(
    untagged,
    expecting = "expected a point: [x, y, z], \"start\", \"end\" or {\"at\": \"start\", \"move\": [x, y, z]}"
)]
enum Point {
    Whole(Side),
    Each([Coordinate; 3]),
    Moved(Moved),
}

/// So far from an end, in the directions there: x, up and out of its board, or along, across and up at a socket.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Moved {
    at: Side,
    #[serde(rename = "move")]
    by: V3,
    /// Takes the x coordinate from elsewhere.
    x: Option<Coordinate>,
}

impl Entry {
    fn name(&self) -> &str {
        match self {
            Self::Wires(c) => &c.name,
            Self::Ribbon(c) => &c.name,
            Self::Mirror(c) => &c.name,
        }
    }
}

impl File {
    fn find(&self, name: &str) -> Result<&Entry, Error> {
        let found = self.cables.iter().find(|c| c.name() == name);
        found.ok_or_else(|| {
            let names: Vec<_> = self.cables.iter().map(Entry::name).collect();
            format!("no cable {name}: {}", names.join(", ")).into()
        })
    }
}

/// Both ends of a cable, to which its points refer.
struct Ends {
    start: Frame,
    end: Frame,
}

impl Ends {
    fn of(&self, side: Side) -> &Frame {
        match side {
            Side::Start => &self.start,
            Side::End => &self.end,
        }
    }

    fn point(&self, point: &Point) -> V3 {
        let one = |c: Coordinate, own: fn(V3) -> f64| match c {
            Coordinate::Number(v) => v,
            Coordinate::Of(side) => own(self.of(side).origin),
        };
        match point {
            Point::Whole(side) => self.of(*side).origin,
            Point::Each([x, y, z]) => [
                one(*x, |[x, _, _]| x),
                one(*y, |[_, y, _]| y),
                one(*z, |[_, _, z]| z),
            ],
            Point::Moved(m) => {
                let [x, y, z] = self.of(m.at).point(m.by);
                [m.x.map_or(x, |x| one(x, |[x, _, _]| x)), y, z]
            }
        }
    }

    fn points(&self, points: &[Point]) -> Vec<V3> {
        points.iter().map(|p| self.point(p)).collect()
    }
}

/// One radius for every corner, so that a way cannot lose one.
fn way(name: &str, points: &[V3], radii: &[f64]) -> Result<Way, Error> {
    if points.len() < 2 || radii.len() != points.len() - 2 {
        let text = format!(
            "{name}: {} points need {} radii, there are {}",
            points.len(),
            points.len().saturating_sub(2),
            radii.len()
        );
        return Err(text.into());
    }
    Ok(Way::new(points, radii))
}

// ---------------------------------------------------------------- the cables

/// Contacts and the direction out of the plug.
struct End {
    contacts: Vec<V3>,
    out: V3,
}

struct Loose<'a> {
    /// From the middle of one plug to that of the other.
    way: Way,
    sleeve: f64,
    wire: f64,
    ends: [End; 2],
    colors: &'a [String],
    open: [f64; 2],
    solids: &'a [Solid],
}

/// Where a ribbon sits on a board.
struct Socket {
    at: V3,
    /// Away from the board.
    up: V3,
    /// Along the ribbon as it leaves.
    along: V3,
    relief: bool,
}

/// Flat cable, wire 1 red, with one fold.
struct Ribbon<'a> {
    section: &'a Section,
    shape: &'a SocketShape,
    wires: usize,
    first: Way,
    second: Way,
    fold: V3,
    /// Directions of both at the fold.
    before: V3,
    after: V3,
    wide: V3,
    side: V3,
    sockets: [Socket; 2],
    /// Place of the mirror across x.
    mirror: Option<f64>,
}

enum Cable<'a> {
    Loose(Loose<'a>),
    Ribbon(Ribbon<'a>),
}

fn middle(points: &[V3]) -> V3 {
    let sum = points.iter().fold([0.0; 3], |a, p| add(a, *p));
    times(sum, 1.0 / points.len() as f64)
}

/// From the point so far along a direction.
fn go(from: V3, way: V3, far: f64) -> V3 {
    add(from, times(way, far))
}

/// An end with the directions there.
struct Placed {
    end: End,
    frame: Frame,
}

fn tip(inputs: &Inputs, tip: &Tip, count: usize) -> Result<Placed, Error> {
    let (contacts, frame): (Vec<V3>, Frame) = match (&tip.plug, &tip.row) {
        (Some(plug), None) => {
            let name: Name = plug.board.parse()?;
            let front = board_parts::in_desk(inputs, name)?;
            let board = Board::read(name)?;
            let pads = &board.part(&plug.reference)?.pads;
            let place = |x, y| {
                let [x, y, z] = front.point([x, y, plug.height]);
                let [own_x, own_y, own_z] = plug.fixed;
                [own_x.unwrap_or(x), own_y.unwrap_or(y), own_z.unwrap_or(z)]
            };
            (pads.iter().map(|p| place(p.x, p.y)).collect(), front)
        }
        (None, Some(row)) => {
            let last = (count.max(1) - 1) as f64;
            let even = || (0..count).map(|i| i as f64 - last / 2.0).collect();
            let places = row.places.clone().unwrap_or_else(even);
            let contacts = places.iter().map(|p| go(row.middle, row.step, *p));
            (contacts.collect(), Frame::leaning(row.middle, row.lean))
        }
        _ => return Err("an end needs a plug or a row".into()),
    };
    if contacts.len() != count {
        return Err(format!("{count} wires, but {} contacts", contacts.len()).into());
    }
    let origin = tip
        .row
        .as_ref()
        .map_or_else(|| middle(&contacts), |r| r.middle);
    let out = tip.out;
    Ok(Placed {
        end: End { contacts, out },
        frame: Frame { origin, ..frame },
    })
}

fn loose<'a>(inputs: &Inputs, wire: f64, c: &'a Wires) -> Result<Loose<'a>, Error> {
    let end = |t| tip(inputs, t, c.colors.len()).map_err(|e| format!("{}: {e}", c.name));
    let (from, to) = (end(&c.from)?, end(&c.to)?);
    Ok(Loose {
        way: way(
            &c.name,
            &Ends {
                start: from.frame,
                end: to.frame,
            }
            .points(&c.way),
            &c.radii,
        )?,
        sleeve: c.sleeve,
        wire,
        ends: [from.end, to.end],
        colors: &c.colors,
        open: c.open,
        solids: &c.solids,
    })
}

fn socket(inputs: &Inputs, seat: &Seat) -> Result<Socket, Error> {
    let name: Name = seat.board.parse()?;
    let front = board_parts::in_desk(inputs, name)?;
    let pads = Board::read(name)?.part(&seat.reference)?.pads.clone();
    let below = if seat.back {
        -board_parts::thickness(inputs)?
    } else {
        0.0
    };
    let pads: Vec<_> = pads.iter().map(|p| [p.x, p.y, below]).collect();
    Ok(Socket {
        at: front.point(middle(&pads)),
        up: times(front.z, if seat.back { -1.0 } else { 1.0 }),
        along: seat.along,
        relief: seat.relief,
    })
}

fn ribbon<'a>(
    inputs: &Inputs,
    file: &'a File,
    c: &Flat,
    mirror: Option<f64>,
) -> Result<Ribbon<'a>, Error> {
    let sockets = [socket(inputs, &c.from)?, socket(inputs, &c.to)?];
    let frame = |s: &Socket| Frame::new(s.at, s.along, s.up);
    let [from, to] = &sockets;
    let ends = Ends {
        start: frame(from),
        end: frame(to),
    };
    let half = file.ribbon.half(c.wires);
    let fold = ends.point(&c.fold);
    let (mut start, second) = (ends.points(&c.first), ends.points(&c.second));
    let (Some(last), Some((next, rest))) = (start.last(), second.split_first()) else {
        return Err(format!("{}: no point beside the fold", c.name).into());
    };
    let before = unit(minus(fold, *last));
    let after = unit(minus(*next, fold));
    start.push(go(fold, before, half));
    let layer = times(c.side, file.ribbon.layers);
    let mut end = vec![add(go(fold, after, -half), layer), add(*next, layer)];
    end.extend(rest);
    Ok(Ribbon {
        section: &file.ribbon,
        shape: &file.socket,
        wires: c.wires,
        first: way(&c.name, &start, &c.first_radii)?,
        second: way(&c.name, &end, &c.second_radii)?,
        fold,
        before,
        after,
        wide: c.wide,
        side: c.side,
        sockets,
        mirror,
    })
}

fn cable<'a>(inputs: &Inputs, file: &'a File, name: &str) -> Result<Cable<'a>, Error> {
    Ok(match file.find(name)? {
        Entry::Wires(c) => Cable::Loose(loose(inputs, file.wire, c)?),
        Entry::Ribbon(c) => Cable::Ribbon(ribbon(inputs, file, c, None)?),
        Entry::Mirror(m) => match file.find(&m.of)? {
            Entry::Ribbon(c) => Cable::Ribbon(ribbon(inputs, file, c, Some(m.x))?),
            Entry::Wires(_) | Entry::Mirror(_) => {
                return Err(format!("{name}: {} is not a ribbon", m.of).into());
            }
        },
    })
}

/// The way of a cable and the middles of its two plugs.
pub struct Route {
    pub way: Way,
    pub start: V3,
    pub end: V3,
}

/// Without drawing it.
pub fn route(inputs: &Inputs, name: &str) -> Result<Route, Error> {
    let file: File = inputs.read("cables")?;
    Ok(match cable(inputs, &file, name)? {
        Cable::Loose(c) => Route {
            start: middle(&c.ends[0].contacts),
            end: middle(&c.ends[1].contacts),
            way: c.way,
        },
        Cable::Ribbon(r) => {
            let half = r.section.half(r.wires);
            let mut pieces = r.first.trimmed(0.0, half).0;
            pieces.extend(r.second.trimmed(half, 0.0).0);
            Route {
                way: Way(pieces),
                start: r.sockets[0].at,
                end: r.sockets[1].at,
            }
        }
    })
}

/// The colours of the wires, from contact 1 on.
pub fn colors(inputs: &Inputs, name: &str) -> Result<Vec<String>, Error> {
    match inputs.read::<File>("cables")?.find(name)? {
        Entry::Wires(c) => Ok(c.colors.clone()),
        Entry::Ribbon(_) | Entry::Mirror(_) => Err(format!("{name} is a ribbon").into()),
    }
}

/// The cables that start at a plug of a board, for the tables and the checks of the boards.
pub fn wiring() -> Result<Vec<Wiring>, Error> {
    let file: File = Inputs::default().read("cables")?;
    let plug = |p: &OnBoard| -> Result<Plug, Error> {
        Ok(Plug {
            board: p.board.parse()?,
            reference: p.reference.clone(),
        })
    };
    let mut out = vec![];
    for entry in file.cables {
        let Entry::Wires(c) = entry else { continue };
        let Some(from) = &c.from.plug else { continue };
        let to = match (&c.to.plug, &c.to.row) {
            (Some(p), _) => Far::Plug(plug(p)?),
            (None, Some(row)) => Far::Part(row.part.clone()),
            (None, None) => return Err(format!("{}: no second end", c.name).into()),
        };
        out.push(Wiring {
            from: plug(from)?,
            to,
            name: c.name,
            wires: c.colors,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------- drawing

/// A finished body.
struct Painted {
    name: String,
    color: String,
}

/// A way in the design.
struct Path {
    sketch: String,
    curves: Vec<String>,
}

/// A design with the bodies of one cable.
struct Sheet<'a> {
    sc: SolidCraft,
    /// Name of the cable, in front of the names of its bodies.
    name: String,
    bodies: Vec<Painted>,
    /// The colours by their names.
    colors: &'a BTreeMap<String, String>,
    count: u32,
}

impl<'a> Sheet<'a> {
    fn new(name: &str, colors: &'a BTreeMap<String, String>) -> Result<Self, Error> {
        Ok(Self {
            sc: SolidCraft::empty()?,
            name: name.replace('-', " "),
            bodies: vec![],
            colors,
            count: 0,
        })
    }

    /// A name for something that does not stay.
    fn work(&mut self) -> String {
        self.count += 1;
        format!("work {}", self.count)
    }

    fn keep(&mut self, body: &str, name: &str, look: &str) -> Done {
        self.sc
            .run("body.rename", json!({"body": body, "name": name}))?;
        let color = self
            .colors
            .get(look)
            .ok_or_else(|| format!("no colour {look}"))?;
        self.bodies.push(Painted {
            name: name.to_owned(),
            color: color.clone(),
        });
        Ok(())
    }

    fn path(&mut self, way: &Way) -> Result<Path, Error> {
        let sketch = self.work();
        self.sc.run("sketch.create3d", json!({"name": sketch}))?;
        let mut curves = vec![];
        for piece in &way.0 {
            let (command, params) = match piece {
                Piece::Line(a, b) => ("sketch.line3d", json!({"points": [a, b]})),
                Piece::Arc { .. } => {
                    let [a, b, c] = [0.0, 0.5, 1.0].map(|t| piece.at(t));
                    ("sketch.arc3d", json!({"start": a, "through": b, "end": c}))
                }
                Piece::Curve(points) => {
                    ("sketch.spline3d.control_point", json!({"points": points}))
                }
            };
            let made = self.sc.run(command, params)?;
            curves.extend(list(field(&made, "curves")).iter().map(word));
        }
        self.sc.run("sketch.finish", json!({}))?;
        Ok(Path { sketch, curves })
    }

    fn tube(&mut self, way: &Way, diameter: f64) -> Result<String, Error> {
        let Path { sketch, curves } = self.path(way)?;
        let body = self.work();
        self.sc.run(
            "solid.pipe",
            json!({"path_sketch": sketch, "path": curves, "diameter": diameter, "body_name": body}),
        )?;
        Ok(body)
    }

    fn block(&mut self, low: V3, high: V3) -> Result<String, Error> {
        let body = self.work();
        let size = minus(high, low);
        self.sc.run(
            "solid.box",
            json!({"corner": low, "length": size[0], "width": size[1], "height": size[2], "operation": "new_body", "body_name": body}),
        )?;
        Ok(body)
    }

    fn round(&mut self, base: V3, axis: V3, radius: f64, height: f64) -> Result<String, Error> {
        let body = self.work();
        self.sc.run(
            "solid.cylinder",
            json!({"base": base, "axis": axis, "radius": radius, "height": height, "operation": "new_body", "body_name": body}),
        )?;
        Ok(body)
    }

    fn combine(&mut self, target: &str, tools: &[String], operation: &str) -> Done {
        self.sc.run(
            "solid.combine",
            json!({"target": target, "tools": tools, "operation": operation, "touching": "one_body"}),
        )?;
        Ok(())
    }

    /// Keeps what lies behind the plane, against its direction.
    fn cut(&mut self, body: &str, at: V3, direction: V3) -> Done {
        self.sc.run(
            "solid.split_body",
            json!({"body": body, "trim_planes": [{"origin": at, "normal": unit(direction)}], "trim_piece": {"sides": [false]}}),
        )?;
        Ok(())
    }

    fn write(mut self, cable: &str) -> Result<usize, Error> {
        let mut by_color: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
        for Painted { name, color } in &self.bodies {
            by_color.entry(color).or_default().push(name);
        }
        for (look, names) in by_color {
            self.sc.run(
                "appearance.assign",
                json!({"bodies": names, "color": look, "opacity": 1}),
            )?;
        }
        let have = self.sc.bodies()?;
        let mut names = vec![];
        for Painted { name, .. } in &self.bodies {
            if have.get(name).is_none_or(|b| b["closed"] != true) {
                return Err(format!("{name} is not a closed body").into());
            }
            names.push(name);
        }
        let file = platform().join(format!("cad/build/cable_{cable}.step"));
        self.sc
            .run("file.export", json!({"path": file, "bodies": names}))?;
        Ok(names.len())
    }
}

/// From a contact into the sleeve: the curve closest to the usual one that does not fold over itself.
fn bent(points: [V3; 3], out: V3, into: V3, wire: f64) -> Option<Way> {
    const STIFF: [f64; 7] = [1.0, 0.7, 1.4, 2.0, 0.45, 3.0, 4.0];
    let all = || STIFF.into_iter().enumerate();
    let mut tries: Vec<_> = all()
        .flat_map(|first| all().map(move |last| (first, last)))
        .collect();
    tries.sort_by_key(|((i, _), (k, _))| i + k);
    let fits = |w: &Way| w.tightest() > 0.55 * wire;
    // A wire that comes from the side of the mouth goes straight in: the sleeve hides its end.
    let straight = unit(minus(points[2], points[1]));
    [into, straight].into_iter().find_map(|into| {
        let mut ways = tries.iter().map(|((_, first), (_, last))| {
            Way::soft(points, times(out, *first), times(into, *last))
        });
        ways.find(fits)
    })
}

/// Returns the length in mm.
fn draw_loose(sheet: &mut Sheet, cable: &Loose) -> Result<f64, Error> {
    let wire = cable.wire;
    let inner = cable.way.trimmed(cable.open[0], cable.open[1]);
    let sleeve = sheet.tube(&inner, cable.sleeve)?;
    let name = sheet.name.clone();
    sheet.keep(&sleeve, &format!("W {name} sleeve"), "sleeve")?;
    let Directions { start, end } = inner.directions();
    let mouths = [
        (inner.at(0.0), start),
        (inner.at(f64::INFINITY), times(end, -1.0)),
    ];
    let room = (cable.sleeve - wire) / 2.0 - 0.15;
    let mut length = inner.length();
    for ((end, (mouth, into)), letter) in cable.ends.iter().zip(mouths).zip(["a", "b"]) {
        let ends = end.contacts.first().zip(end.contacts.last());
        let (head, tail) = ends.ok_or("a plug without contacts")?;
        let row = minus(*tail, *head);
        let Across { first, second } = across(into, unit(row));
        let mut longest: f64 = 0.0;
        for (i, (contact, look)) in end.contacts.iter().zip(cable.colors).enumerate() {
            // The wires lie in the sleeve in the order of the contacts, so none crosses another.
            let last = (end.contacts.len() - 1) as f64;
            let f = (2.0 * i as f64 - last) / last;
            let g = if i % 2 == 1 { 0.9 } else { -0.9 } * (1.0 - f * f).max(0.0).sqrt();
            let inside = add(
                add(times(first, room * f), times(second, room * g)),
                times(into, 1.5),
            );
            let points = [
                go(*contact, end.out, -1.2),
                go(*contact, end.out, 1.4),
                add(mouth, inside),
            ];
            let place = format!("W {name} {letter}{} {look}", i + 1);
            let way = bent(points, end.out, into, wire)
                .ok_or_else(|| format!("{place}: no room to bend"))?;
            let long = way.length();
            let body = sheet
                .tube(&way, wire)
                .map_err(|e| format!("{place}: {e}"))?;
            sheet.keep(&body, &place, look)?;
            longest = longest.max(long);
        }
        length += longest;
    }
    for solid in cable.solids {
        let mut boxes = vec![];
        for [low, high] in &solid.boxes {
            boxes.push(sheet.block(*low, *high)?);
        }
        let (body, more) = boxes.split_first().ok_or("a solid without a box")?;
        if let Some(h) = &solid.hole {
            let hole = sheet.round(h.base, h.axis, h.radius, h.height)?;
            sheet.combine(body, &[hole], "cut")?;
        }
        if !more.is_empty() {
            sheet.combine(body, more, "join")?;
        }
        sheet.keep(body, &format!("W {name} {}", solid.name), &solid.color)?;
    }
    Ok(length)
}

/// The cross section of wires joined by thin webs, as sketch curves. `x`: middles of the wires. `flat`: how far a web
/// reaches out in front of the first one, when another colour lies there.
fn section(
    sheet: &mut Sheet,
    shape: &Section,
    plane: &Frame,
    x: &[f64],
    flat: Option<f64>,
) -> Result<String, Error> {
    let (round, web) = (shape.wire / 2.0, shape.web / 2.0);
    let name = sheet.work();
    sheet.sc.run(
        "sketch.create",
        json!({"plane": {"origin": plane.origin, "x_dir": plane.x, "y_dir": plane.y}, "name": name}),
    )?;
    let reach = (round * round - web * web).sqrt();
    let mut arc = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        sheet.sc.run(
            "sketch.arc.three_point",
            json!({"start": a, "through": b, "end": c}),
        )
    };
    let ends = x.first().copied().zip(x.last().copied());
    let (first, last) = ends.ok_or("a ribbon without wires")?;
    if x.len() == 1 {
        sheet.sc.run(
            "sketch.circle.center",
            json!({"center": [first, 0], "diameter": 2.0 * round}),
        )?;
        sheet.sc.run("sketch.finish", json!({}))?;
        return Ok(name);
    }
    for side in [1.0, -1.0] {
        for (i, x) in x.iter().enumerate() {
            let open = i > 0 || flat.is_some();
            if open && *x < last {
                arc(
                    [x - reach, side * web],
                    [*x, side * round],
                    [x + reach, side * web],
                )?;
            }
        }
    }
    if flat.is_none() {
        arc(
            [first + reach, web],
            [first - round, 0.0],
            [first + reach, -web],
        )?;
    }
    arc(
        [last - reach, web],
        [last + round, 0.0],
        [last - reach, -web],
    )?;
    for side in [1.0, -1.0] {
        for [one, next] in x.array_windows() {
            let ends = [[one + reach, side * web], [next - reach, side * web]];
            sheet.sc.run("sketch.line", json!({"points": ends}))?;
        }
    }
    if let Some(out) = flat {
        let (near, far) = (first - reach, first - out);
        let ends = [[near, web], [far, web], [far, -web], [near, -web]];
        sheet.sc.run("sketch.line", json!({"points": ends}))?;
    }
    sheet.sc.run("sketch.finish", json!({}))?;
    Ok(name)
}

/// A block over the whole width of a socket.
struct Slab {
    y: [f64; 2],
    z: [f64; 2],
}

/// Long axis y, z 0 on the board.
fn draw_socket(sheet: &mut Sheet, r: &Ribbon, socket: &Socket) -> Result<String, Error> {
    let shape = r.shape;
    let half = f64::midpoint(r.wires as f64 / 2.0 * shape.pitch, shape.longer);
    let [_, top] = if socket.relief {
        shape.relief
    } else {
        shape.cover
    };
    let posts = [shape.body[0], top];
    let inner = half - shape.posts;
    let mut blocks = vec![
        Slab {
            y: [-half, half],
            z: shape.body,
        },
        Slab {
            y: [-half, half],
            z: shape.cover,
        },
        Slab {
            y: [-half, -inner],
            z: posts,
        },
        Slab {
            y: [inner, half],
            z: posts,
        },
    ];
    if socket.relief {
        blocks.push(Slab {
            y: [-half, half],
            z: shape.relief,
        });
    }
    let x = shape.width / 2.0;
    let mut bodies = vec![];
    for Slab { y, z } in blocks {
        bodies.push(sheet.block([-x, y[0], z[0]], [x, y[1], z[1]])?);
    }
    let body = bodies.remove(0);
    // The two ends first: the covers only touch them.
    bodies.rotate_left(1);
    sheet.combine(&body, &bodies, "join")?;
    let place = Frame::new(socket.at, unit(socket.along), unit(socket.up));
    sheet.sc.run(
        "solid.move",
        json!({"bodies": [body], "matrix": place.matrix(), "tolerance": 1e-3}),
    )?;
    Ok(body)
}

fn draw_ribbon(sheet: &mut Sheet, r: &Ribbon) -> Result<f64, Error> {
    let x: Vec<f64> = (0..r.wires)
        .map(|i| r.section.pitch * (i as f64 - (r.wires - 1) as f64 / 2.0))
        .collect();
    let sign = if dot(r.wide, r.after) > 0.0 {
        1.0
    } else {
        -1.0
    };
    let cut = minus(r.before, r.after);
    let along = times(unit(add(r.before, r.after)), sign);
    let name = sheet.name.clone();
    let &Section {
        pitch,
        wire,
        bend: thick,
        layers,
        ..
    } = r.section;
    let round = wire / 2.0;
    // The web of the grey wires ends just before the red one.
    let web = pitch - round - 0.01;
    let (red, grey) = x.split_first().ok_or("a ribbon without wires")?;
    let red = std::slice::from_ref(red);
    for (look, wires, flat) in [("red", red, None), ("grey", grey, Some(web))] {
        let mut pieces = vec![];
        for (way, wide) in [(&r.first, r.wide), (&r.second, times(r.before, sign))] {
            let plane = Frame::new(way.at(0.0), unit(wide), way.directions().start);
            let profile = section(sheet, r.section, &plane, wires, flat)?;
            let Path { sketch, curves } = sheet.path(way)?;
            let body = sheet.work();
            sheet.sc.run(
                "solid.sweep",
                json!({"sketch": profile, "path_sketch": sketch, "path": curves, "operation": "new", "body_name": body}),
            )?;
            sheet.cut(&body, r.fold, cut)?;
            pieces.push(body);
        }
        // Half a tube joins the two layers along the fold, which is longer by the root of 2.
        let ends = wires.first().zip(wires.last());
        let (head, tail) = ends.ok_or("a ribbon without wires")?;
        let from = head - flat.unwrap_or(round);
        let length = (tail + round - from) * 2f64.sqrt();
        let base = go(go(r.fold, r.side, layers / 2.0), along, from * 2f64.sqrt());
        let bend = sheet.round(base, along, f64::midpoint(layers, thick), length)?;
        let hollow = sheet.round(base, along, (layers - thick) / 2.0, length)?;
        sheet.combine(&bend, &[hollow], "cut")?;
        sheet.cut(&bend, r.fold, times(cut, -1.0))?;
        let first = pieces.remove(0);
        pieces.insert(0, bend);
        sheet.combine(&first, &pieces, "join")?;
        sheet.keep(&first, &format!("W {name} {look}"), look)?;
    }
    for (socket, letter) in r.sockets.iter().zip(["a", "b"]) {
        let body = draw_socket(sheet, r, socket)?;
        sheet.keep(&body, &format!("CON IDC {name} {letter} socket"), "socket")?;
    }
    if let Some(x) = r.mirror {
        let bodies: Vec<String> = sheet.bodies.iter().map(|b| b.name.clone()).collect();
        for body in bodies {
            let copy = sheet.work();
            let plane = json!({"origin": [x, 0, 0], "normal": [1, 0, 0]});
            sheet.sc.run(
                "solid.mirror",
                json!({"bodies": [body], "plane": plane, "body_name": copy}),
            )?;
            sheet.sc.run(
                "body.rename",
                json!({"body": body, "name": format!("left {body}")}),
            )?;
            sheet
                .sc
                .run("body.rename", json!({"body": copy, "name": body}))?;
        }
    }
    Ok(r.first.length() + r.second.length() - 2.0 * r.section.half(r.wires))
}

struct Drawn {
    /// Whole mm.
    length: i32,
    bodies: usize,
}

#[expect(clippy::cast_possible_truncation, reason = "less than a metre")]
fn draw(inputs: &Inputs, file: &File, name: &str) -> Result<Drawn, Error> {
    let mut sheet = Sheet::new(name, &file.colors)?;
    let length = match cable(inputs, file, name)? {
        Cable::Loose(c) => draw_loose(&mut sheet, &c)?,
        Cable::Ribbon(r) => draw_ribbon(&mut sheet, &r)?,
    };
    Ok(Drawn {
        length: length.round() as i32,
        bodies: sheet.write(name)?,
    })
}

pub fn write(inputs: &Inputs, names: &[String]) -> Done {
    let cables: File = inputs.read("cables")?;
    let names: Vec<&str> = if names.is_empty() {
        cables.cables.iter().map(Entry::name).collect()
    } else {
        names.iter().map(String::as_str).collect()
    };
    std::fs::create_dir_all(platform().join("cad/build"))?;
    let file = platform().join("cad/lengths.json");
    let mut lengths: BTreeMap<String, Value> = serde_json::from_slice(&std::fs::read(&file)?)?;
    let mut faults = vec![];
    for group in names.chunks(5) {
        for (name, done) in group
            .iter()
            .zip(parallel(group, |n| draw(inputs, &cables, n)))
        {
            match done {
                Ok(Drawn { length, bodies }) => {
                    println!("{name}: {length} mm, {bodies} bodies");
                    lengths.insert((*name).to_owned(), json!(length));
                }
                Err(e) => faults.push(format!("{name}: {e}")),
            }
        }
    }
    let mut text = vec![];
    let format = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    lengths.serialize(&mut serde_json::Serializer::with_formatter(
        &mut text, format,
    ))?;
    std::fs::write(&file, text)?;
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults.join("\n").into())
    }
}

#[cfg(test)]
mod tests {
    use super::super::frame::cross;
    use super::*;

    #[test]
    fn every_cable_has_a_way_from_plug_to_plug() {
        let inputs = Inputs::default();
        for entry in inputs.read::<File>("cables").unwrap().cables {
            let name = entry.name();
            let Route { way, start, end } = route(&inputs, name).unwrap();
            // A ribbon starts inside its socket, above the board.
            for (at, end) in [(way.at(0.0), start), (way.at(f64::INFINITY), end)] {
                let d = minus(at, end);
                assert!(dot(d, d).sqrt() < 11.0, "{name}: {at:?} {end:?}");
            }
            assert!(way.length() > 30.0 && way.length() < 260.0, "{name}");
        }
    }

    const Z: V3 = [0.0, 0.0, 1.0];

    #[test]
    fn a_frame_beside_a_wire_stands_square() {
        let square = Across {
            first: [1.0, 0.0, 0.0],
            second: cross(Z, [1.0, 0.0, 0.0]),
        };
        assert_eq!(across(Z, [1.0, 0.0, 5.0]), square);
    }
}
