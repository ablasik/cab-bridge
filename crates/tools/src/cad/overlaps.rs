//! Every body of the desk against every other one, and both levers over their travel against what stands still.
//! SolidCraft measures the exact shapes. An overlap of more than `least` that is not `meant` is a fault.

use std::collections::BTreeMap;

use regex_lite::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::bodies::{Names, bounds, bounds_of, homes, plain, volume};
use super::frame::Bounds;
use super::input::{Desk, Inputs};
use super::solidcraft::{SolidCraft, field, list, word};
use crate::boards::parallel;
use crate::{Done, Error};

/// Sessions of SolidCraft that work side by side.
const SHARES: usize = 4;

/// overlaps.json. All names are regular expressions. Those of `meant` match from the start of the name.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    /// Smaller overlaps are no fault, mm³.
    least: f64,
    meant: Vec<Meant>,
    /// Parts that sit in others: when more of them than this share lies inside, a hole is missing.
    held: Vec<Held>,
    /// Beginnings of the names of what holds them without a hole of its own.
    seats: Vec<String>,
    travel: Travel,
    pads: Pads,
    around: Around,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Meant {
    one: String,
    other: String,
    #[serde(rename = "why")]
    _why: String,
}

/// The beginning of a name and a share of the volume.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Held {
    part: String,
    share: f64,
}

/// Of the levers, whole degrees.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Travel {
    from: i32,
    to: i32,
    step: usize,
}

/// Pads that always need the rotor behind them.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Pads {
    pad: String,
    count: usize,
    behind: String,
    /// The least share of their face.
    covered: f64,
}

/// What is told about the room around the grips.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Around {
    of: String,
    what: String,
    not: String,
    /// mm
    within: f64,
    show: usize,
}

/// Two parts that may lie in each other, by the start of their names.
struct Fitting {
    one: Regex,
    other: Regex,
}

struct Rules {
    file: File,
    desk: Desk,
    meant: Vec<Fitting>,
    names: Names,
    volumes: BTreeMap<String, f64>,
}

impl Rules {
    fn new(
        file: File,
        desk: Desk,
        names: Names,
        volumes: BTreeMap<String, f64>,
    ) -> Result<Self, Error> {
        let start = |r: &str| Regex::new(&format!("^(?:{r})"));
        let meant = file.meant.iter();
        let meant = meant.map(|m| {
            Ok(Fitting {
                one: start(&m.one)?,
                other: start(&m.other)?,
            })
        });
        Ok(Self {
            meant: meant.collect::<Result<_, Error>>()?,
            file,
            desk,
            names,
            volumes,
        })
    }

    fn meant(&self, Pair { a, b }: &Pair) -> bool {
        let (p, q) = (self.names.real(a), self.names.real(b));
        let (p, q) = (plain(&p), plain(&q));
        let fits = |p, q| {
            self.meant
                .iter()
                .any(|m| m.one.is_match(p) && m.other.is_match(q))
        };
        // The legs of one chip. Two copies of any other part have the same name as well, and must not meet.
        let legs = p.contains(" lead") || q.contains(" lead");
        let chip = |n: &str| n.split(" lead").next().map(str::to_owned);
        fits(p, q) || fits(q, p) || (legs && chip(p) == chip(q))
    }

    /// The least volume that shows a missing hole: a large share of a screw or an insert lies inside another part.
    fn swallowed(&self, Pair { a, b }: &Pair) -> Option<f64> {
        let held = |n: &str| self.file.held.iter().find(|h| n.starts_with(&h.part));
        let one = |a: &str, b: &str| {
            let (x, y) = (self.names.real(a), self.names.real(b));
            let seat = self.file.seats.iter().any(|s| y.starts_with(s.as_str()));
            let share = held(&x).filter(|_| held(&y).is_none() && !seat)?.share;
            Some(share * self.volumes.get(a).unwrap_or(&1e9))
        };
        match (one(a, b), one(b, a)) {
            (Some(x), Some(y)) => Some(x.min(y)),
            (x, y) => x.or(y),
        }
    }

    /// From which volume on an overlap is a fault. None: never.
    fn limit(&self, pair: &Pair) -> Option<f64> {
        if self.meant(pair) {
            return self.swallowed(pair).map(|v| v.max(self.file.least));
        }
        Some(self.file.least)
    }
}

/// The names of two bodies, a list of two in the files.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "[String; 2]", into = "[String; 2]")]
pub struct Pair {
    pub a: String,
    pub b: String,
}

impl Pair {
    pub fn new(a: &str, b: &str) -> Self {
        Self {
            a: a.to_owned(),
            b: b.to_owned(),
        }
    }

    fn has(&self, is: impl Fn(&str) -> bool) -> bool {
        is(&self.a) || is(&self.b)
    }
}

impl From<[String; 2]> for Pair {
    fn from([a, b]: [String; 2]) -> Self {
        Self { a, b }
    }
}

impl From<Pair> for [String; 2] {
    fn from(Pair { a, b }: Pair) -> Self {
        [a, b]
    }
}

pub struct Overlap {
    pub pair: Pair,
    /// mm³
    pub volume: f64,
}

struct Boxed<'a> {
    name: &'a str,
    bounds: Bounds,
}

fn boxed<'a>(names: &[&'a String], bodies: &Map<String, Value>) -> Result<Vec<Boxed<'a>>, Error> {
    let one = |name: &&'a String| {
        let bounds = bounds(&bodies[name.as_str()])?;
        Ok(Boxed { name, bounds })
    };
    names.iter().map(one).collect()
}

/// Pairs whose boxes overlap.
fn close(a: &[&String], b: &[&String], bodies: &Map<String, Value>) -> Result<Vec<Pair>, Error> {
    let (a, b) = (boxed(a, bodies)?, boxed(b, bodies)?);
    let mut out = vec![];
    for one in &a {
        let near = b.iter().filter(|b| one.bounds.meets(&b.bounds, 0.01));
        out.extend(near.map(|b| Pair::new(one.name, b.name)));
    }
    Ok(out)
}

/// The volume that every pair shares, from `least` mm³ on. A pair that could not be measured is an error.
pub fn shared(sc: &mut SolidCraft, pairs: &[Pair], least: f64) -> Result<Vec<Overlap>, Error> {
    if pairs.is_empty() {
        return Ok(vec![]);
    }
    let found = sc.run(
        "inspect.clearance",
        json!({"pairs": pairs, "min_volume": least}),
    )?;
    for key in ["unchecked", "not_checked"] {
        if let Some(first) = list(field(&found, key)).first() {
            return Err(format!("{key}: {first}").into());
        }
    }
    let overlaps = field(&found, "overlaps")
        .as_array()
        .ok_or("no list of overlaps")?;
    let volume = |o: &Value| {
        let volume = o["volume_mm3"]
            .as_f64()
            .ok_or("an overlap without a volume")?;
        let pair = Pair {
            a: word(&o["a"]),
            b: word(&o["b"]),
        };
        Ok(Overlap { pair, volume })
    };
    overlaps.iter().map(volume).collect()
}

fn ours(bodies: &Map<String, Value>, names: &Names, not_in_desk: &str) -> Vec<String> {
    let other = |n: &String| n.contains(not_in_desk) || names.home(n).starts_with(not_in_desk);
    bodies.keys().filter(|n| !other(n)).cloned().collect()
}

fn faults(rules: &Rules, mut found: Vec<Overlap>) -> Vec<String> {
    found.retain(|o| rules.limit(&o.pair).is_some_and(|limit| o.volume > limit));
    found.sort_by(|a, b| b.volume.total_cmp(&a.volume));
    let said =
        |Overlap { pair, volume }: &Overlap| format!("  {volume:.1} mm3: {} | {}", pair.a, pair.b);
    found.iter().map(said).collect()
}

/// The desk with both levers at zero.
struct AtRest {
    rules: Rules,
    faults: Vec<String>,
}

/// Everything as it stands, both levers at zero.
fn at_rest(file: File, desk: Desk) -> Result<AtRest, Error> {
    let mut sc = SolidCraft::open(&desk.model())?;
    let bodies = sc.bodies()?;
    let names = Names::new(homes(&mut sc)?, bodies.keys())?;
    let ours = ours(&bodies, &names, &desk.left_out);
    let volumes = ours
        .iter()
        .map(|n| (n.clone(), volume(&bodies, n).unwrap_or(0.0)));
    let rules = Rules::new(file, desk, names, volumes.collect())?;
    let all: Vec<_> = ours.iter().collect();
    let mut pairs = close(&all, &all, &bodies)?;
    pairs.retain(|p| p.a < p.b);
    let near = pairs.len();
    pairs.retain(|p| rules.limit(p).is_some());
    println!(
        "{} bodies, {near} pairs close together, {} to measure",
        ours.len(),
        pairs.len()
    );
    let shares: Vec<Vec<Pair>> = (0..SHARES)
        .map(|k| pairs.iter().skip(k).step_by(SHARES).cloned().collect())
        .collect();
    drop(sc);
    let results = parallel(&shares, |pairs| {
        shared(&mut SolidCraft::open(&rules.desk.model())?, pairs, 0.01)
    });
    let mut found = vec![];
    for result in results {
        found.extend(result?);
    }
    let faults = faults(&rules, found);
    println!("not meant: {}", faults.len());
    Ok(AtRest { rules, faults })
}

const PROBE: &str = "Probe behind ";

struct Probe {
    name: String,
    /// mm³
    volume: f64,
}

/// A thin disc just behind the face of every friction pad: all of it has to lie in the rotor.
fn probes(
    sc: &mut SolidCraft,
    pads: &Pads,
    bodies: &Map<String, Value>,
) -> Result<Vec<Probe>, Error> {
    let mut out = vec![];
    let is_pad = Regex::new(&pads.pad)?;
    for pad in bodies.keys().filter(|n| is_pad.is_match(n)) {
        let Bounds { low, high } = bounds(&bodies[pad])?;
        let radius = (high[2] - low[2]) / 2.0;
        let name = format!("{PROBE}{pad}");
        let base = [
            high[0] + 0.5,
            f64::midpoint(low[1], high[1]),
            f64::midpoint(low[2], high[2]),
        ];
        sc.run(
            "solid.cylinder",
            json!({"base": base, "axis": "X", "radius": radius, "height": 0.2, "operation": "new_body", "body_name": name}),
        )?;
        let volume = std::f64::consts::PI * radius * radius * 0.2;
        out.push(Probe { name, volume });
    }
    if out.len() != pads.count {
        return Err(format!("{} pads, {} expected", out.len(), pads.count).into());
    }
    Ok(out)
}

fn drive(sc: &mut SolidCraft, levers: &[String], angle: i32) -> Result<Map<String, Value>, Error> {
    for joint in levers {
        sc.run(
            "joint.drive",
            json!({"joint": joint, "value": angle, "quiet": true}),
        )?;
    }
    sc.bodies()
}

/// Bodies that stand elsewhere when the levers are pushed.
fn moving(sc: &mut SolidCraft, rules: &Rules, ours: &[String]) -> Result<Vec<String>, Error> {
    let (levers, travel) = (&rules.desk.levers, &rules.file.travel);
    let (pulled, pushed) = (
        drive(sc, levers, travel.to)?,
        drive(sc, levers, travel.from)?,
    );
    let mut out = vec![];
    for name in ours {
        if bounds_of(&pulled, name)?.differs(&bounds_of(&pushed, name)?, 0.05) {
            out.push(name.clone());
        }
    }
    Ok(out)
}

/// What a share of the angles showed.
struct Turned {
    faults: Vec<String>,
    /// Bodies that move with the levers.
    movers: usize,
    /// Pairs measured on their way.
    pairs: usize,
}

/// The discs at an angle that the rotor does not cover.
fn uncovered(rules: &Rules, probes: &[Probe], behind: &[Overlap], angle: i32) -> Vec<String> {
    let mut out = vec![];
    for Probe { name, volume } in probes {
        let covered = behind.iter().filter(|o| o.pair.has(|n| n == name));
        let share = covered.map(|o| o.volume).sum::<f64>() / volume;
        if share < rules.file.pads.covered {
            let percent = share * 100.0;
            out.push(format!(
                "  {name}: only {percent:.0} % is rotor at {angle} degrees"
            ));
        }
    }
    out
}

/// The levers at these angles: overlaps, and how much of the pads the rotor does not cover.
fn turned(rules: &Rules, angles: &[i32]) -> Result<Turned, Error> {
    let mut sc = SolidCraft::open(&rules.desk.model())?;
    let start = sc.bodies()?;
    let ours = ours(&start, &rules.names, &rules.desk.left_out);
    let moving = moving(&mut sc, rules, &ours)?;
    let probes = probes(&mut sc, &rules.file.pads, &start)?;
    let still: Vec<_> = ours.iter().filter(|n| !moving.contains(n)).collect();
    let movers: Vec<_> = moving.iter().collect();
    let rotor = Regex::new(&rules.file.pads.behind)?;
    let rotors = movers.iter().copied().filter(|n| rotor.is_match(n));
    let rotors: Vec<_> = rotors.collect();
    let discs: Vec<_> = probes.iter().map(|p| &p.name).collect();
    let (mut out, mut count) = (vec![], 0);
    for angle in angles {
        let bodies = drive(&mut sc, &rules.desk.levers, *angle)?;
        let mut pairs = close(&movers, &still, &bodies)?;
        pairs.retain(|p| !rules.meant(p));
        count += pairs.len();
        pairs.extend(close(&discs, &rotors, &bodies)?);
        let found = shared(&mut sc, &pairs, 0.01)?.into_iter();
        let (behind, found): (Vec<_>, Vec<_>) =
            found.partition(|o| o.pair.has(|n| n.starts_with(PROBE)));
        let bad = faults(rules, found);
        out.extend(bad.iter().map(|f| format!("{f} at {angle} degrees")));
        out.extend(uncovered(rules, &probes, &behind, *angle));
    }
    Ok(Turned {
        faults: out,
        movers: moving.len(),
        pairs: count,
    })
}

/// A body near a grip.
struct Neighbour {
    name: String,
    /// mm
    distance: f64,
}

/// What stands around a grip that is pushed or pulled to its stop.
fn around(rules: &Rules, angle: i32) -> Result<Vec<String>, Error> {
    let mut sc = SolidCraft::open(&rules.desk.model())?;
    let bodies = drive(&mut sc, &rules.desk.levers, angle)?;
    let ours = ours(&bodies, &rules.names, &rules.desk.left_out);
    let rule = &rules.file.around;
    let (of, what, not) = (
        Regex::new(&rule.of)?,
        Regex::new(&rule.what)?,
        Regex::new(&rule.not)?,
    );
    let still = |n: &&String| what.is_match(n) && !not.is_match(n);
    let still: Vec<_> = ours.iter().filter(still).collect();
    let mut out = vec![];
    for grip in ours.iter().filter(|n| of.is_match(n)) {
        let pairs: Vec<_> = still.iter().map(|s| [grip, *s]).collect();
        let found = sc.run(
            "inspect.clearance",
            json!({"pairs": pairs, "clearance": rule.within}),
        )?;
        let mut gaps: Vec<_> = list(field(&found, "near"))
            .iter()
            .filter_map(|n| {
                let (a, b) = (word(&n["a"]), word(&n["b"]));
                let other = if a == *grip { b } else { a };
                Some(Neighbour {
                    name: other,
                    distance: n["distance_mm"].as_f64()?,
                })
            })
            .collect();
        gaps.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        let text = gaps
            .iter()
            .take(rule.show)
            .map(|n| format!("{:.1} {}", n.distance, n.name));
        out.push(format!(
            "  {grip} at {angle}, nearest: {}",
            text.collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(out)
}

pub fn run(inputs: &Inputs) -> Done {
    let (file, desk): (File, Desk) = (inputs.read("overlaps")?, inputs.read("desk")?);
    if file.travel.step == 0 {
        return Err("overlaps.json: the step of the travel is 0".into());
    }
    // The file is read: it must be what the window shows.
    let open = SolidCraft::window()?.shown(&desk.model())?;
    if open.is_some_and(|d| field(&d, "dirty") == true) {
        return Err("the open desk is not saved: save it first".into());
    }
    let AtRest { rules, mut faults } = at_rest(file, desk)?;
    let travel = &rules.file.travel;
    let angles: Vec<i32> = (travel.from..=travel.to).step_by(travel.step).collect();
    let shares: Vec<Vec<i32>> = (0..SHARES)
        .map(|k| angles.iter().skip(k).step_by(SHARES).copied().collect())
        .collect();
    let (mut movers, mut pairs) = (0, 0);
    for result in parallel(&shares, |angles| turned(&rules, angles)) {
        let found = result?;
        faults.extend(found.faults);
        movers = found.movers;
        pairs += found.pairs;
    }
    println!("{movers} bodies move, {pairs} pairs measured on their way");
    for lines in parallel(&[travel.from, travel.to], |angle| around(&rules, *angle)) {
        println!("{}", lines?.join("\n"));
    }
    if faults.is_empty() {
        println!("no overlap that is not meant, the pads always have the rotor behind them");
        return Ok(());
    }
    Err(format!("{} faults:\n{}", faults.len(), faults.join("\n")).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_overlaps_are_meant_and_a_missing_hole_is_seen() {
        let names = ["Body5 (Kit:1/Screw M2x6 lid:3)", "Frame", "Rotor"].map(String::from);
        let names = Names::new([].into(), names.iter()).unwrap();
        let volumes = [("Insert M3 a".to_owned(), 100.0)].into();
        let rules = {
            let inputs = Inputs::default();
            let (file, desk) = (inputs.read("overlaps"), inputs.read("desk"));
            Rules::new(file.unwrap(), desk.unwrap(), names, volumes).unwrap()
        };
        let meant = |a: &str, b: &str| rules.meant(&Pair::new(a, b));
        let limit = |a: &str, b: &str| rules.limit(&Pair::new(a, b));
        assert!(meant("Belt 252-2MGT3-6", "Rotor") && meant("Rotor", "Belt 252-2MGT3-6"));
        assert!(meant("Body5 (Kit:1/Screw M2x6 lid:3)", "Housing"));
        assert!(meant("Main U1 lead", "Main U1 (Board:1/x:1)"));
        assert!(!meant("Frame", "Frame (Lever module:2/Frame:1)"));
        assert!(!meant("Frame", "Rotor") && !meant("Rotor", "Housing"));
        assert_eq!(limit("Frame", "Rotor"), Some(rules.file.least));
        assert_eq!(limit("Insert M3 a", "Housing"), Some(50.0));
        assert_eq!(limit("Belt 252-2MGT3-6", "Rotor"), None);
    }
}
