//! Small contacts below the limit of `overlaps`: the solids of a package, the clips of the encoders, the travel of the
//! knobs, the holders of the display and the port of the buzzer. Reads the private desk, which has the encoders of the
//! maker with their free spring clips, and changes nothing.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::board_parts::in_desk;
use super::bodies::{bounds, bounds_of};
use super::frame::{Bounds, Frame, V3, each};
use super::input::{Desk, Inputs};
use super::overlaps::{Overlap, Pair, shared};
use super::solidcraft::{SolidCraft, field, list, word};
use crate::boards::{Board, Name, parallel, projects};
use crate::{Done, Error};

/// mm³
const NOTHING: f64 = 1e-6;

/// fit.json
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    /// Footprints whose solids must not lie in each other.
    packages: Vec<String>,
    /// Bodies of the desk that must not lie in each other.
    #[schemars(with = "Vec<[String; 2]>")]
    apart: Vec<Pair>,
    ports: Vec<Port>,
    encoders: Vec<Encoder>,
    clips: Clips,
}

/// The way of a sound, in the frame of its part.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Port {
    board: String,
    reference: String,
    body: String,
    housing: String,
    /// The opening: nothing of the part itself lies in it.
    #[serde(rename = "port")]
    opening: Block,
    /// Nothing of the desk lies in it.
    way: Block,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Block {
    middle: V3,
    size: V3,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Encoder {
    board: String,
    reference: String,
    /// Of the board in the desk, degrees.
    lean: f64,
    laminate: String,
    plate: String,
    #[serde(rename = "encoder")]
    whole: String,
    /// The knob keeps clear of them too.
    beside: Vec<String>,
    knob: String,
    /// How far the knob is pushed, mm.
    travel: Vec<f64>,
}

/// The two outer bends of the spring clips of an encoder in the edges of their holes.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Clips {
    /// Least and largest distance beside the middle of the part.
    beside: [f64; 2],
    /// Largest distance across.
    across: f64,
    /// Largest size, along and across.
    size: [f64; 2],
    /// mm³
    volume: f64,
}

fn apart(sc: &mut SolidCraft, pairs: &[Pair]) -> Done {
    let found = shared(sc, pairs, NOTHING)?;
    match found.first() {
        None => Ok(()),
        Some(Overlap { pair, volume }) => {
            let Pair { a, b } = pair;
            Err(format!("{a} and {b} overlap by {volume:.6} mm³").into())
        }
    }
}

/// The distance of two bodies that do not touch.
fn gap(sc: &mut SolidCraft, a: &str, b: &str) -> Result<f64, Error> {
    let found = sc.run(
        "inspect.clearance",
        json!({"pairs": [[a, b]], "clearance": 100}),
    )?;
    let near = list(field(&found, "near"))
        .first()
        .and_then(|n| n["distance_mm"].as_f64());
    near.filter(|d| *d > 0.0)
        .ok_or_else(|| format!("{a} touches {b}").into())
}

/// The solids of one part must not lie in each other.
fn package(name: &str) -> Result<String, Error> {
    let mut sc = SolidCraft::empty()?;
    sc.insert(&projects().join(format!("3dmodels/{name}.step")))?;
    let bodies: Vec<String> = sc.bodies()?.into_iter().map(|b| b.0).collect();
    let mut pairs = vec![];
    for (i, a) in bodies.iter().enumerate() {
        pairs.extend(bodies.iter().skip(i + 1).map(|b| Pair::new(a, b)));
    }
    apart(&mut sc, &pairs)?;
    Ok(format!("{name}: {} solids lie apart", bodies.len()))
}

/// A block in a frame of its own, for a check.
fn block(sc: &mut SolidCraft, name: &str, at: &Frame, block: &Block) -> Done {
    let low = each(block.middle, block.size, |middle, size| middle - size / 2.0);
    let [x, y, z] = block.size;
    sc.run(
        "solid.box",
        json!({"corner": low, "length": x, "width": y, "height": z, "operation": "new_body", "body_name": name}),
    )?;
    sc.run(
        "solid.move",
        json!({"bodies": [name], "matrix": at.matrix()}),
    )?;
    Ok(())
}

fn port(inputs: &Inputs, desk: &Desk, p: &Port) -> Result<String, Error> {
    let mut sc = SolidCraft::open(&desk.model())?;
    let bodies = sc.bodies()?;
    let name: Name = p.board.parse()?;
    let board = Board::read(name)?;
    let part = board.part(&p.reference)?;
    let front = in_desk(inputs, name)?;
    let at = Frame {
        origin: front.point([part.x, part.y, 0.0]),
        ..front
    };
    let at = at.turned(f64::from(part.angle));
    let (sound, port) = ("Fit sound", "Fit port");
    block(&mut sc, sound, &at, &p.way)?;
    block(&mut sc, port, &at, &p.opening)?;
    let (body, housing) = (p.body.as_str(), p.housing.as_str());
    let way = sc.bodies()?;
    let way = bounds_of(&way, sound)?;
    let mut pairs = vec![Pair::new(body, port), Pair::new(body, housing)];
    for (name, info) in &bodies {
        if bounds(info)?.meets(&way, 0.0) {
            pairs.push(Pair::new(sound, name));
        }
    }
    apart(&mut sc, &pairs)?;
    let gap = gap(&mut sc, body, housing)?;
    Ok(format!(
        "{}: port clear, {gap:.3} mm to the housing",
        p.reference
    ))
}

fn plates(desk: &Desk, pairs: &[Pair]) -> Result<String, Error> {
    let mut sc = SolidCraft::open(&desk.model())?;
    let have = sc.bodies()?;
    let missing = |p: &&Pair| !have.contains_key(&p.a) || !have.contains_key(&p.b);
    if let Some(Pair { a, b }) = pairs.iter().find(missing) {
        return Err(format!("no body {a} or {b}").into());
    }
    apart(&mut sc, pairs)?;
    Ok(format!("{} pairs lie apart", pairs.len()))
}

/// Only the two outer bends of the spring clips may lie in the board.
fn clips(limit: &Clips, name: &str, [x, y]: [f64; 2], hits: &Map<String, Value>) -> Done {
    if hits.len() != 2 {
        return Err(format!("{name}: {} contacts with the board, 2 expected", hits.len()).into());
    }
    let mut sides = vec![];
    for hit in hits.values() {
        let around = bounds(hit)?;
        let ([long, wide, _], [middle, across, _]) = (around.size(), around.middle());
        let off = middle - x;
        let volume = hit["volume_mm3"]
            .as_f64()
            .ok_or("a contact without a volume")?;
        let fits = limit.beside[0] < off.abs()
            && off.abs() < limit.beside[1]
            && (across - y).abs() < limit.across
            && long <= limit.size[0]
            && wide <= limit.size[1]
            && volume < limit.volume;
        if !fits {
            let Bounds { low, high } = around;
            return Err(format!(
                "{name}: unexpected contact {low:.3?} to {high:.3?}, {volume:.4} mm³"
            )
            .into());
        }
        sides.push(off > 0.0);
    }
    if matches!(sides[..], [a, b, ..] if a == b) {
        return Err(format!("{name}: both contacts are on one side").into());
    }
    Ok(())
}

/// The board leans: copies are laid flat, x and y as those of the board and its front on z 0.
fn encoder(desk: &Desk, limit: &Clips, e: &Encoder) -> Result<String, Error> {
    let mut sc = SolidCraft::open(&desk.model())?;
    let reference = &e.reference;
    let mut bodies = vec![&e.laminate, &e.plate, &e.whole, &e.knob];
    bodies.extend(&e.beside);
    let back = format!("{} deg", -e.lean);
    let mut flat = vec![];
    for body in &bodies {
        let made = sc.run(
            "solid.move",
            json!({"bodies": [body], "copy": true, "axis": [1, 0, 0], "angle": back, "origin": [0, 0, 0]}),
        )?;
        let copy = list(field(&made, "created_bodies")).first().map(word);
        flat.push(copy.ok_or_else(|| format!("no copy of {body}"))?);
    }
    let [board, plate, body, knob, beside @ ..] = flat.as_slice() else {
        return Err("an encoder without its parts".into());
    };
    let laid = sc.bodies()?;
    let Bounds { low, high } = bounds_of(&laid, board)?;
    let knobs = Board::read(e.board.parse()?)?;
    let part = knobs.part(reference)?;
    let to = [
        knobs.bounds.left - low[0],
        knobs.bounds.lower - low[1],
        -high[2],
    ];
    sc.run("solid.move", json!({"bodies": flat, "translate": to}))?;
    apart(&mut sc, &[Pair::new(body, plate), Pair::new(knob, body)])?;
    let mut gaps = vec![];
    let mut pushed = 0.0;
    for travel in &e.travel {
        let step = pushed - travel;
        if step.abs() > f64::EPSILON {
            sc.run(
                "solid.move",
                json!({"bodies": [knob], "translate": [0, 0, step]}),
            )?;
            pushed = *travel;
        }
        for fixed in std::iter::once(plate).chain(beside) {
            let gap = gap(&mut sc, knob, fixed).map_err(|e| format!("{e} at {travel} mm"))?;
            gaps.push(format!("{gap:.3}"));
        }
    }
    // Last, because it uses both up.
    let before = sc.bodies()?;
    let cut = sc.run(
        "solid.combine",
        json!({"target": body, "tools": [board], "operation": "intersect", "touching": "separate"}),
    )?;
    let mut hits = sc.bodies()?;
    let new: Vec<String> = list(field(&cut, "created_bodies"))
        .iter()
        .map(word)
        .collect();
    hits.retain(|n, _| n == body || new.contains(n) || !before.contains_key(n));
    clips(limit, reference, [part.x, part.y], &hits)?;
    Ok(format!(
        "{reference}: both clips in the board; knob to the plate and the others over its travel: {}",
        gaps.join(", ")
    ))
}

enum Check<'a> {
    Plates,
    Port(&'a Port),
    Encoder(&'a Encoder),
}

pub fn run(inputs: &Inputs) -> Done {
    let (file, desk): (File, Desk) = (inputs.read("fit")?, inputs.read("desk")?);
    let mut faults = vec![];
    let mut say = |results: Vec<Result<String, String>>| {
        for result in results {
            match result {
                Ok(text) => println!("{text}"),
                Err(e) => faults.push(e),
            }
        }
    };
    say(parallel(&file.packages, |p| package(p)));
    let mut checks = vec![Check::Plates];
    checks.extend(file.ports.iter().map(Check::Port));
    checks.extend(file.encoders.iter().map(Check::Encoder));
    // Every one reads the whole desk.
    for some in checks.chunks(4) {
        say(parallel(some, |check| match check {
            Check::Plates => plates(&desk, &file.apart),
            Check::Port(p) => port(inputs, &desk, p),
            Check::Encoder(e) => encoder(&desk, &file.clips, e),
        }));
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults.join("\n").into())
    }
}
