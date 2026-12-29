//! Room between solder joints, and no part under or inside another one. The footprints have no courtyard, so KiCad does
//! not see that. Read its list after a change of the placement.

use geo::Coord;

use super::kicad::{Board, Edges, Hole, Part, Size, Turn, right_angle};
use crate::{Done, Error};

/// Bodies larger than their pads: left, lower, right and upper edge from the middle, in the direction in which the model
/// is drawn, looking at the side of the part.
const BODIES: [Body; 35] = [
    body("BOURNS_PEC11R_4", [-6.25, -6.7, 6.25, 6.7]),
    body("CP_63x77", [-3.3, -3.3, 3.3, 3.3]),
    body("C_1210", [-1.6, -1.25, 1.6, 1.25]),
    body("GCT_USB4105", [-4.47, -3.675, 4.47, 3.675]),
    body("HVSSOP8", [-1.5, -1.5, 1.5, 1.5]),
    body("IDC_2x05", [-4.475, -10.15, 4.475, 10.15]),
    body("IDC_2x08", [-4.475, -13.96, 4.475, 13.96]),
    body("JST_B2B_PH", [-2.95, -2.8, 2.95, 1.7]),
    body("JST_B4B_XH", [-6.2, -3.4, 6.2, 2.35]),
    body("JST_B8B_PH", [-8.95, -2.8, 8.95, 1.7]),
    body("JST_B8B_XH", [-11.2, -3.4, 11.2, 2.35]),
    body("JST_B9B_PH", [-9.95, -2.8, 9.95, 1.7]),
    body("JST_S8B_PH", [-1.35, -8.95, 6.25, 8.95]),
    body("MICROSD_DM3AT", [-6.925, -7.975, 6.925, 7.975]),
    body("MLT_8530", [-4.25, -4.25, 4.25, 4.25]),
    body("OMRON_A6T_2", [-3.1, -3.01, 3.1, 3.01]),
    body("POGO_11", [-1.0, -1.0, 1.0, 1.0]),
    body("PTC_1812", [-1.7, -2.35, 1.7, 2.35]),
    body("PTC_2920", [-4.0, -2.7, 4.0, 2.7]),
    body("QFN24_4x4", [-2.0, -2.0, 2.0, 2.0]),
    body("QFN64_9x9", [-4.5, -4.5, 4.5, 4.5]),
    body("R_2512", [-3.2, -1.6, 3.2, 1.6]),
    body("SMB", [-2.25, -1.8, 2.25, 1.8]),
    body("SOD123", [-0.9, -1.4, 0.9, 1.4]),
    body("SOIC28", [-3.75, -9.1, 3.75, 9.1]),
    body("SOIC8", [-1.95, -2.5, 1.95, 2.5]),
    body("SOIC8_485", [-1.95, -2.45, 1.95, 2.45]),
    body("SOT223", [-3.25, -1.75, 3.25, 1.75]),
    body("SRN6045", [-3.0, -3.0, 3.0, 3.0]),
    body("TANT_A", [-1.6, -0.8, 1.6, 0.8]),
    body("TPSM33615", [-1.75, -2.25, 1.75, 2.25]),
    body("TSSOP16", [-2.2, -2.5, 2.2, 2.5]),
    body("TSSOP20", [-2.2, -3.25, 2.2, 3.25]),
    body("VSON10_3x3", [-1.5, -1.5, 1.5, 1.5]),
    body("XTAL_3225", [-1.6, -1.25, 1.6, 1.25]),
];

struct Body {
    footprint: &'static str,
    edges: Edges,
}

const fn body(footprint: &'static str, [left, lower, right, upper]: [f64; 4]) -> Body {
    let edges = Edges {
        left,
        lower,
        right,
        upper,
    };
    Body { footprint, edges }
}

/// Stand on sockets or hang above the board: only their legs count.
const ABOVE: [&str; 2] = ["PICO_SOCKET", "ONPOW_GQ16F"];

fn apart(a: &Edges, b: &Edges) -> f64 {
    let x = (a.left - b.right).max(b.left - a.right).max(0.0);
    let y = (a.lower - b.upper).max(b.lower - a.upper).max(0.0);
    x.hypot(y)
}

fn cross(a: &Edges, b: &Edges) -> bool {
    a.right > b.left && a.left < b.right && a.upper > b.lower && a.lower < b.upper
}

fn around(Coord { x, y }: Coord, size: Size) -> Edges {
    let (w, h) = (size.width, size.height);
    Edges {
        left: x - w / 2.0,
        lower: y - h / 2.0,
        right: x + w / 2.0,
        upper: y + h / 2.0,
    }
}

/// A place without a size.
fn spot(x: f64, y: f64) -> Edges {
    around(
        Coord { x, y },
        Size {
            width: 0.0,
            height: 0.0,
        },
    )
}

/// The body as it lies on its board. None: a small part, the sockets of the Pico or a button.
fn body_of(p: &Part) -> Result<Option<Edges>, Error> {
    let Some(Body { edges: e, .. }) = BODIES.iter().find(|b| b.footprint == p.fp) else {
        return Ok(None);
    };
    let Turn { cos: c, sin: s } = right_angle(p.angle)?;
    let k = if p.front { 1.0 } else { -1.0 };
    let turn = |u: f64, v: f64| Coord {
        x: p.x + k * (c * u - s * v),
        y: p.y + s * u + c * v,
    };
    let (a, b) = (turn(e.left, e.lower), turn(e.right, e.upper));
    Ok(Some(Edges {
        left: a.x.min(b.x),
        lower: a.y.min(b.y),
        right: a.x.max(b.x),
        upper: a.y.max(b.y),
    }))
}

fn two(v: f64) -> f64 {
    super::kicad::round(v, 2)
}

/// Two joints or parts that stand close.
#[derive(PartialEq, PartialOrd)]
struct Close {
    /// Between the middles of two joints.
    distance: Option<f64>,
    gap: f64,
    a: String,
    b: String,
}

impl std::fmt::Debug for Close {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { gap, a, b, .. } = self;
        match self.distance {
            Some(distance) => write!(f, "({distance:?}, {gap:?}, {a:?}, {b:?})"),
            None => write!(f, "({gap:?}, {a:?}, {b:?})"),
        }
    }
}

/// How many pairs of joints are listed, the closest first.
const MOST: usize = 12;

fn joints(b: &Board) -> Vec<Close> {
    let pads = b
        .parts
        .iter()
        .flat_map(|p| p.pads.iter().map(move |pad| (p, pad)));
    let pads: Vec<_> = pads.filter(|p| p.1.kind.through()).collect();
    let mut out = vec![];
    for (i, (p, a)) in pads.iter().enumerate() {
        for (q, c) in pads.iter().skip(i + 1) {
            let d = (a.x - c.x).hypot(a.y - c.y);
            let gap = d - a.kind.size().height / 2.0 - c.kind.size().height / 2.0;
            if p.reference != q.reference && (d < 3.0 || gap < 0.8) {
                let label = |p: &Part, number: &str| format!("{}.{number}", p.reference);
                out.push(Close {
                    distance: Some(two(d)),
                    gap: two(gap),
                    a: label(p, &a.number),
                    b: label(q, &c.number),
                });
            }
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let more = out.len().saturating_sub(MOST);
    if more > 0 {
        println!(
            "{} has {more} more joints close together than the {MOST} in the list",
            b.name
        );
    }
    out.truncate(MOST);
    out
}

/// Nothing under or inside another part.
fn overlaps(b: &Board) -> Result<Vec<String>, Error> {
    let mut out = vec![];
    for p in &b.parts {
        let above = |p: &Part| ABOVE.contains(&p.fp.as_str());
        let Some(k) = body_of(p)?.filter(|_| !above(p)) else {
            continue;
        };
        for c in b.parts.iter().filter(|c| c.reference != p.reference) {
            for pad in &c.pads {
                let through = pad.kind.through();
                // A round pad is as wide as high here.
                let mut size = pad.kind.size();
                if through {
                    size.width = size.height;
                }
                let e = around(Coord { x: pad.x, y: pad.y }, size);
                let inside = e.right > k.left + 0.01
                    && e.left < k.right - 0.01
                    && e.upper > k.lower + 0.01
                    && e.lower < k.upper - 0.01;
                if inside && (through || c.front == p.front) {
                    out.push(format!(
                        "{}.{} under {}",
                        c.reference, pad.number, p.reference
                    ));
                }
            }
            let other = body_of(c)?
                .filter(|_| !above(c) && c.front == p.front && p.reference < c.reference);
            if other.is_some_and(|j| cross(&j, &k)) {
                out.push(format!("{} and {} overlap", p.reference, c.reference));
            }
        }
        for Hole { x, y, .. } in &b.holes {
            if apart(&k, &spot(*x, *y)) < 1.95 {
                out.push(format!("{} against the screw at {x:?},{y:?}", p.reference));
            }
        }
    }
    Ok(out)
}

/// Small parts that miss the line of a neighbour by a little look crooked.
fn crooked(b: &Board) -> Vec<String> {
    let small = |p: &&Part| p.fp == "R_0805" || p.fp == "C_0805";
    let small: Vec<&Part> = b.parts.iter().filter(small).collect();
    let mut out = vec![];
    for (i, u) in small.iter().enumerate() {
        for v in small.iter().skip(i + 1) {
            let (x, y) = ((u.x - v.x).abs(), (u.y - v.y).abs());
            for (off, along) in [(x, y), (y, x)] {
                if 0.02 < off && off < 0.6 && along < 9.0 {
                    out.push(format!("{} and {} by {off:.2}", u.reference, v.reference));
                }
            }
        }
    }
    out
}

/// A part with the box around its body and pads.
struct Extent<'a> {
    part: &'a Part,
    edges: Edges,
}

fn extent(p: &Part) -> Result<Extent<'_>, Error> {
    let mut e = body_of(p)?.unwrap_or(Edges {
        left: f64::INFINITY,
        lower: f64::INFINITY,
        right: -f64::INFINITY,
        upper: -f64::INFINITY,
    });
    for pad in &p.pads {
        let pad = around(Coord { x: pad.x, y: pad.y }, pad.kind.size());
        e = Edges {
            left: e.left.min(pad.left),
            lower: e.lower.min(pad.lower),
            right: e.right.max(pad.right),
            upper: e.upper.max(pad.upper),
        };
    }
    Ok(Extent { part: p, edges: e })
}

/// Parts closer than 1 mm, bodies and pads together: only where the legs of a chip force it. Nothing counts that stands
/// under the Pico.
fn close(b: &Board) -> Result<Vec<Close>, Error> {
    let all = b.parts.iter().map(extent).collect::<Result<Vec<_>, _>>()?;
    let pico = all
        .iter()
        .find(|a| a.part.reference == "A1")
        .map(|a| a.edges);
    let under = |e: &Edges| {
        let (x, y) = (
            f64::midpoint(e.left, e.right),
            f64::midpoint(e.lower, e.upper),
        );
        pico.is_some_and(|p| p.left < x && x < p.right && p.lower < y && y < p.upper)
    };
    let mut out = vec![];
    for Extent { part: p, edges: e } in &all {
        for Extent { part: q, edges: f } in &all {
            let (a, c) = (&p.reference, &q.reference);
            let with_pico = a == "A1" || c == "A1";
            if a >= c || p.front != q.front || (with_pico && (under(e) || under(f))) {
                continue;
            }
            let gap = two(apart(e, f));
            if gap < 0.995 {
                out.push(Close {
                    distance: None,
                    gap,
                    a: a.clone(),
                    b: c.clone(),
                });
            }
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out)
}

fn at_screws(b: &Board) -> Vec<String> {
    let mut out = vec![];
    for p in &b.parts {
        for pad in p.pads.iter().filter(|p| !p.kind.through()) {
            for Hole { x, y, .. } in &b.holes {
                let at = Coord { x: pad.x, y: pad.y };
                if apart(&around(at, pad.kind.size()), &spot(*x, *y)) < 3.0 {
                    out.push(format!("{}.{}", p.reference, pad.number));
                }
            }
        }
    }
    out
}

pub fn run() -> Done {
    for b in Board::all()? {
        let name = &b.name;
        println!(
            "{name} through-hole joints of different parts closer than 3 mm or with under 0.8 mm between pads: {:?}",
            joints(&b)
        );
        println!("{name} parts under or in other parts: {:?}", overlaps(&b)?);
        println!("{name} nearly in line: {:?}", crooked(&b));
        println!("{name} parts closer than 1 mm: {:?}", close(&b)?);
        println!("{name} pads within 3 mm of a screw: {:?}", at_screws(&b));
    }
    Ok(())
}
