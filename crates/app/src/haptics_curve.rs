//! The force curve document and what may be done with it.
//! Angles are whole 0.01 degrees and forces whole 0.01 N, in the file and on the wire.

use std::collections::{BTreeMap, BTreeSet};

use cab_bridge::commands::controller::CurvePoint;
use cab_bridge_scene::Side;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::controller::Lever;
use crate::feels::{self, Feel, factory};
use crate::number::whole;

/// The end of the travel.
pub const END: i32 = 4444;
/// Where the model of the lever stops, in degrees.
pub const STOP: f64 = 44.3;
pub const MAX_POINTS: usize = 80;
pub const MAX_DETENTS: usize = 8;
const MAX_CURVES: usize = 160;
const MAX_FILE: usize = 32768;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Knot {
    pub x: i32,
    pub away: i32,
    pub back: i32,
}

impl Knot {
    pub fn force(&self, way: Way) -> i32 {
        match way {
            Way::Away => self.away,
            Way::Back => self.back,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Away,
    Back,
}

/// The directions that an edit changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ways {
    One(Way),
    Both,
}

impl Ways {
    fn has(self, way: Way) -> bool {
        self == Self::Both || self == Self::One(way)
    }
}

/// A place on the chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub x: i32,
    pub force: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Detent {
    pub x: i32,
    pub width: i32,
    pub force: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub version: u8,
    pub name: String,
    pub base: u8,
    pub strength: u8,
    pub damping: u8,
    pub friction: i32,
    pub spring: i32,
    pub points: Vec<Knot>,
    pub detents: Vec<Detent>,
}

impl Profile {
    /// The document with its name trimmed, or None when any value is out of bounds.
    pub fn checked(&self) -> Option<Self> {
        let mut p = self.clone();
        let trimmed = p.name.trim().to_owned();
        p.name = trimmed;
        let force = |f: i32| (-600..=600).contains(&f);
        let angle = |x: i32| (-END..=END).contains(&x);
        let ok = p.version == 1
            && (1..=64).contains(&p.name.chars().count())
            && factory().iter().any(|f| f.id == p.base)
            && (25..=100).contains(&p.strength)
            && p.damping <= 100
            && (0..=120).contains(&p.friction)
            && (0..=10).contains(&p.spring)
            && (2..=MAX_POINTS).contains(&p.points.len())
            && p.detents.len() <= MAX_DETENTS
            && p.points
                .iter()
                .all(|k| angle(k.x) && force(k.away) && force(k.back))
            && p.points.first().is_some_and(|k| k.x == -END)
            && p.points.last().is_some_and(|k| k.x == END)
            && (p.points.iter().zip(p.points.iter().skip(1))).all(|(a, b)| b.x > a.x)
            && p.detents.iter().all(|d| {
                angle(d.x)
                    && (100..=3000).contains(&d.width)
                    && (1..=400).contains(&d.force)
                    && 2 * d.x.abs() + d.width <= 2 * END
            });
        ok.then_some(p)
    }

    pub fn feel(&self) -> &'static Feel {
        feel(self.base)
    }
}

/// The factory feel of a number, or the nearest one for a number that has none.
#[expect(
    clippy::indexing_slicing,
    reason = "clamped into the feels, and the firmware has some"
)]
pub fn feel(id: u8) -> &'static Feel {
    let all = factory();
    &all[usize::from(id).clamp(1, all.len()) - 1]
}

pub fn from_preset(f: &Feel, name: &str) -> Profile {
    Profile {
        version: 1,
        name: name.into(),
        base: f.id,
        strength: 100,
        damping: 0,
        friction: 0,
        spring: 0,
        detents: Vec::new(),
        points: f
            .points
            .iter()
            .map(|p| Knot {
                x: p.angle,
                away: p.force,
                back: p.force,
            })
            .collect(),
    }
}

/// Rounds half upwards, as the wire format has always done.
fn round(v: f64) -> i32 {
    whole((v + 0.5).floor())
}

/// Two neighbouring points of a curve.
#[derive(Clone, Copy)]
struct Segment {
    from: Knot,
    to: Knot,
}

/// The segment that `x` is in, the last one for what lies beyond. None for less than two points.
fn segment(points: &[Knot], x: f64) -> Option<Segment> {
    let mut pairs = points.iter().zip(points.iter().skip(1));
    let last = points.iter().rev().nth(1).zip(points.last());
    let found = pairs.find(|(_, to)| f64::from(to.x) >= x).or(last);
    found.map(|(&from, &to)| Segment { from, to })
}

pub fn force_at(points: &[Knot], x: f64, way: Way) -> f64 {
    // No curve, no force.
    let Some(Segment { from: a, to: b }) = segment(points, x) else {
        return 0.0;
    };
    let part = ((x - f64::from(a.x)) / f64::from(b.x - a.x)).clamp(0.0, 1.0);
    f64::from(a.force(way)) + f64::from(b.force(way) - a.force(way)) * part
}

/// What no curve may change: the neutral segment and the emergency braking.
#[derive(Clone, Debug)]
pub struct Guard {
    pub lo: Knot,
    pub hi: Knot,
    pub brake: Vec<Knot>,
}

impl Guard {
    pub fn locked(&self, x: i32) -> bool {
        (self.lo.x..=self.hi.x).contains(&x) || self.brake.last().is_some_and(|b| x <= b.x)
    }
}

/// Same integer truncation and endpoints as `ForceCurve::fits` on the Pico.
/// Without the desk, use the preset's nearest restoring flank for the preview.
pub fn protected_range(f: &Feel, lever: Option<&Lever>) -> Guard {
    let p = from_preset(f, "").points;
    let own = lever.filter(|l| l.feel == Some(f.id));
    let at = if f.brake {
        END
    } else if f.id == feels::DRAGON_CRUISE {
        -END
    } else if let Some(l) = own.filter(|l| l.points & 7 == 7) {
        let way = if l.high > l.low { 36000 } else { -36000 };
        (l.neutral - i32::midpoint(l.high, l.low)) * way / 16000
    } else if let Some(zero) = f.zero {
        zero
    } else {
        p.iter()
            .zip(p.iter().skip(1))
            .filter(|(a, b)| a.away > 0 && b.away <= 0)
            .map(|(a, b)| {
                round(f64::from(a.x) + f64::from((b.x - a.x) * a.away) / f64::from(a.away - b.away))
            })
            .min_by_key(|root| root.abs())
            .unwrap_or(0)
    };
    let zone = own.map_or(0, |l| round(l.emergency * 10.0)).max(
        if matches!(f.id, feels::IMPULS_DRIVE | feels::ELF_DRIVE) {
            145
        } else {
            0
        },
    );
    let last = -END + zone.max(145) * 9 + 200;
    let brake = if zone > 0 || f.brake {
        let end = p.iter().position(|k| k.x >= last).map_or(0, |i| i + 1);
        p.iter().take(end).copied().collect()
    } else {
        Vec::new()
    };
    // Without a segment to keep, the whole travel is locked.
    let kept = segment(&p, f64::from(at)).unwrap_or(Segment {
        from: Knot {
            x: -END,
            away: 0,
            back: 0,
        },
        to: Knot {
            x: END,
            away: 0,
            back: 0,
        },
    });
    Guard {
        lo: kept.from,
        hi: kept.to,
        brake,
    }
}

pub struct Compiled {
    pub points: Vec<Knot>,
    /// The reason it may not drive the motor, as a text from the catalogue.
    pub error: Option<&'static str>,
}

impl Compiled {
    pub fn wire(&self) -> Vec<CurvePoint> {
        // A force beyond the wire format is refused by `error` long before.
        let n = |v: i32| i16::try_from(v).unwrap_or(if v < 0 { i16::MIN } else { i16::MAX });
        let point = |k: &Knot| CurvePoint {
            x: n(k.x),
            away: n(k.away),
            back: n(k.back),
        };
        self.points.iter().map(point).collect()
    }
}

/// The table the motor follows: the points with spring, detents and friction.
pub fn compile(p: &Profile, guard: &Guard) -> Compiled {
    let boundary = guard.brake.last().map(|k| k.x);
    let mut xs: BTreeSet<i32> = p.points.iter().map(|k| k.x).collect();
    for d in &p.detents {
        xs.extend((-2..=2).map(|i| d.x + round(f64::from(i * d.width) / 4.0)));
    }
    let points: Vec<Knot> = xs
        .into_iter()
        .map(|x| {
            // Spring pulls towards the protected interval. It does not shift neutral.
            let outside = x - x.clamp(guard.lo.x.min(guard.hi.x), guard.hi.x);
            let mut bias = -f64::from(p.spring) * f64::from(outside) / 100.0;
            for d in &p.detents {
                let t = f64::from((x - d.x) * 2) / f64::from(d.width);
                let sign = if t == 0.0 { 0.0 } else { t.signum() };
                bias -= sign * f64::from(d.force) * (1.0 - (2.0 * t.abs() - 1.0).abs()).max(0.0);
            }
            let fade = boundary.map_or(1.0, |b| (f64::from(x - b) / 700.0).clamp(0.0, 1.0));
            bias *= fade;
            let friction =
                f64::from(p.friction) * (f64::from(END - x.abs()) / 200.0).min(1.0) * fade;
            let at = f64::from(x);
            Knot {
                x,
                away: round(force_at(&p.points, at, Way::Away) + bias - friction),
                back: round(force_at(&p.points, at, Way::Back) + bias + friction),
            }
        })
        .collect();
    let error = validate(&points, guard);
    Compiled { points, error }
}

pub fn validate(points: &[Knot], guard: &Guard) -> Option<&'static str> {
    let Guard { lo, hi, brake } = guard;
    if brake
        .iter()
        .enumerate()
        .any(|(i, a)| points.get(i) != Some(a))
    {
        return Some(/* tr */ "Keep the emergency braking segment");
    }
    if points.len() > MAX_POINTS {
        return Some(/* tr */ "Too many points");
    }
    let pushes_in = points.first().is_none_or(|p| p.away < 0);
    let pushes_out = points.last().is_none_or(|p| p.back > 0);
    if points.len() < 2 || pushes_in || pushes_out {
        return Some(/* tr */ "Force points outside travel");
    }
    if [lo, hi].iter().any(|g| !points.iter().any(|p| p.x == g.x)) {
        return Some(/* tr */ "Keep the original neutral segment");
    }
    let before = std::iter::once(None).chain(points.iter().map(Some));
    for (before, p) in before.zip(points) {
        if p.away > p.back || p.back - p.away > 300 {
            return Some(/* tr */ "Check directional resistance");
        }
        if p.away < -600 || p.back > 600 {
            return Some(/* tr */ "Force exceeds 6 N");
        }
        if (lo.x..=hi.x).contains(&p.x) {
            let span = hi.x - lo.x;
            let off =
                (p.away + p.back - 2 * lo.away) * span - 2 * (hi.away - lo.away) * (p.x - lo.x);
            if off.abs() > span {
                return Some(/* tr */ "Keep the original neutral segment");
            }
        }
        if let Some(a) = before {
            let dx = p.x - a.x;
            for dy in [p.away - a.away, p.back - a.back] {
                if dx <= 0 || 10 * dy < -24 * dx || 10 * dy > 38 * dx {
                    return Some(/* tr */ "Slope too steep");
                }
            }
        }
    }
    None
}

/// Moves a point as far towards `to` as the limits allow. None when nothing may move.
pub fn move_point(p: &Profile, i: usize, ways: Ways, guard: &Guard, to: Spot) -> Option<Profile> {
    let points = &p.points;
    let old = *points.get(i)?;
    if guard.locked(old.x) || guard.locked(to.x) {
        return None;
    }
    let left = i.checked_sub(1).and_then(|i| points.get(i));
    let right = points.get(i + 1);
    let min = left.map_or(-END, |k| k.x + 1);
    let max = right.map_or(END, |k| k.x - 1);
    let next = if left.is_none() || right.is_none() {
        old.x
    } else {
        to.x.max(min).min(max)
    };
    // Keep the edited force inside both adjacent slope cones and the dissipative
    // directional band. The compiled sum is checked separately.
    let mut floor = if left.is_none() { 0 } else { -600 };
    let mut ceiling = if right.is_none() { 0 } else { 600 };
    let slope = |per: f64, dx: i32| whole((per * f64::from(dx)).floor());
    for way in [Way::Away, Way::Back].into_iter().filter(|w| ways.has(*w)) {
        if let Some(left) = left {
            floor = floor.max(left.force(way) - slope(2.4, next - left.x));
            ceiling = ceiling.min(left.force(way) + slope(3.8, next - left.x));
        }
        if let Some(right) = right {
            floor = floor.max(right.force(way) - slope(3.8, right.x - next));
            ceiling = ceiling.min(right.force(way) + slope(2.4, right.x - next));
        }
    }
    let (least, most) = match ways {
        Ways::Both => (floor, ceiling),
        Ways::One(Way::Away) => (old.back - 300, old.back),
        Ways::One(Way::Back) => (old.away, old.away + 300),
    };
    floor = floor.max(least);
    ceiling = ceiling.min(most);
    if floor > ceiling {
        return None;
    }
    let value = to.force.clamp(floor, ceiling);
    let force = |way| if ways.has(way) { value } else { old.force(way) };
    let mut moved = p.clone();
    *moved.points.get_mut(i)? = Knot {
        x: next,
        away: force(Way::Away),
        back: force(Way::Back),
    };
    Some(moved)
}

/// The force in newtons at a lever that moves at `speed` rad/s.
pub fn sample_force(points: &[Knot], x: f64, speed: f64) -> f64 {
    let (a, b) = (
        force_at(points, x, Way::Away),
        force_at(points, x, Way::Back),
    );
    (a + b + (a - b) * (speed / 2.4).clamp(-1.0, 1.0)) / 200.0
}

/// Where a free lever is and how fast it moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    /// In degrees.
    pub x: f64,
    /// In rad/s.
    pub velocity: f64,
}

/// Free response at the grip. Integrate with small fixed substeps so contact with a stop cannot depend on the refresh
/// rate.
pub fn release(points: &[Knot], p: &Profile, from: Motion, seconds: f64) -> Motion {
    let Motion {
        mut x,
        mut velocity,
    } = from;
    let seconds = seconds.min(0.05);
    let n = (seconds * 1000.0).ceil();
    let dt = seconds / n;
    for _ in 0..whole(n) {
        let torque =
            0.105 * sample_force(points, x * 100.0, velocity) * f64::from(p.strength) / 100.0;
        let drag = 0.03 * (0.75 + 0.25 * f64::from(p.damping) / 100.0);
        velocity += dt * (torque - drag * velocity) / (0.00086 + 0.000_005_7 * 16.0);
        x += (dt * velocity).to_degrees();
        if x.abs() > STOP {
            x = x.signum() * STOP;
            velocity = 0.0;
        }
    }
    Motion { x, velocity }
}

/// A newly added stable equilibrium on the traction side should be explicit.
pub fn extra_rest(points: &[Knot], base: &Feel, guard: &Guard) -> bool {
    if base.brake {
        return false;
    }
    let roots = |knots: &[Knot]| -> Vec<f64> {
        knots
            .iter()
            .zip(knots.iter().skip(1))
            .filter_map(|(a, b)| {
                let (y0, y1) = (a.away + a.back, b.away + b.back);
                (y0 > 0 && y1 <= 0)
                    .then(|| f64::from(a.x) + f64::from((b.x - a.x) * y0) / f64::from(y0 - y1))
            })
            .collect()
    };
    let original = roots(&from_preset(base, "").points);
    roots(points)
        .into_iter()
        .any(|x| x > f64::from(guard.hi.x) && !original.iter().any(|r| (r - x).abs() < 50.0))
}

/// A curve from a file.
pub fn imported(json: &str) -> Option<Profile> {
    if json.len() > MAX_FILE {
        return None;
    }
    serde_json::from_str::<Profile>(json).ok()?.checked()
}

/// The saved curves that can be read. Others stay in the file as they are.
pub fn library(saved: &[Value]) -> Vec<Profile> {
    saved
        .iter()
        .filter_map(|v| Profile::deserialize(v).ok()?.checked())
        .collect()
}

fn is_named(value: &Value, name: &str) -> bool {
    (value.get("name").and_then(Value::as_str)).is_some_and(|n| n.trim() == name)
}

/// Stores a curve in place of one with the same name. False when it is invalid or the library is full.
pub fn upsert(saved: &mut Vec<Value>, p: &Profile) -> bool {
    let Some(value) = p.checked().and_then(|p| serde_json::to_value(p).ok()) else {
        return false;
    };
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let others = saved.iter().filter(|v| !is_named(v, name)).count();
    if others >= MAX_CURVES {
        return false;
    }
    saved.retain(|v| !is_named(v, name));
    saved.push(value);
    true
}

pub fn remove(saved: &mut Vec<Value>, links: &mut BTreeMap<String, String>, name: &str) {
    saved.retain(|v| !is_named(v, name));
    links.retain(|_, n| n != name);
}

/// The key of the curve of one lever of one vehicle.
pub fn binding(vehicle: &str, side: Side) -> String {
    serde_json::json!([vehicle, side.index()]).to_string()
}

/// The curves of a vehicle stay with it under its new name. `remains`: there is still one with the old name.
pub fn rename(links: &mut BTreeMap<String, String>, old: &str, new: &str, remains: bool) {
    for side in Side::ALL {
        let (from, to) = (binding(old, side), binding(new, side));
        // What an earlier vehicle of the new name had is not for this one.
        links.remove(&to);
        if let Some(curve) = links.get(&from).cloned() {
            links.insert(to, curve);
        }
        if !remains {
            links.remove(&from);
        }
    }
}

/// Another vehicle that gets this name later has no curves from this one.
pub fn forget(links: &mut BTreeMap<String, String>, vehicle: &str) {
    for side in Side::ALL {
        links.remove(&binding(vehicle, side));
    }
}

#[cfg(test)]
#[path = "haptics_curve_tests.rs"]
mod tests;
