//! Room between solder joints, and no part under or inside another one. The footprints have no courtyard, so KiCad does
//! not see that. Read its list after a change of the placement.

use super::kicad::{Board, Part, right_angle};
use crate::{Done, Error};

/// Bodies larger than their pads: left, lower, right and upper edge from the middle, in the direction in which the model
/// is drawn, looking at the side of the part.
const BODY: [(&str, [f64; 4]); 35] = [
    ("BOURNS_PEC11R_4", [-6.25, -6.7, 6.25, 6.7]),
    ("CP_63x77", [-3.3, -3.3, 3.3, 3.3]),
    ("C_1210", [-1.6, -1.25, 1.6, 1.25]),
    ("GCT_USB4105", [-4.47, -3.675, 4.47, 3.675]),
    ("HVSSOP8", [-1.5, -1.5, 1.5, 1.5]),
    ("IDC_2x05", [-4.475, -10.15, 4.475, 10.15]),
    ("IDC_2x08", [-4.475, -13.96, 4.475, 13.96]),
    ("JST_B2B_PH", [-2.95, -2.8, 2.95, 1.7]),
    ("JST_B4B_XH", [-6.2, -3.4, 6.2, 2.35]),
    ("JST_B8B_PH", [-8.95, -2.8, 8.95, 1.7]),
    ("JST_B8B_XH", [-11.2, -3.4, 11.2, 2.35]),
    ("JST_B9B_PH", [-9.95, -2.8, 9.95, 1.7]),
    ("JST_S8B_PH", [-1.35, -8.95, 6.25, 8.95]),
    ("MICROSD_DM3AT", [-6.925, -7.975, 6.925, 7.975]),
    ("MLT_8530", [-4.25, -4.25, 4.25, 4.25]),
    ("OMRON_A6T_2", [-3.1, -3.01, 3.1, 3.01]),
    ("POGO_11", [-1.0, -1.0, 1.0, 1.0]),
    ("PTC_1812", [-1.7, -2.35, 1.7, 2.35]),
    ("PTC_2920", [-4.0, -2.7, 4.0, 2.7]),
    ("QFN24_4x4", [-2.0, -2.0, 2.0, 2.0]),
    ("QFN64_9x9", [-4.5, -4.5, 4.5, 4.5]),
    ("R_2512", [-3.2, -1.6, 3.2, 1.6]),
    ("SMB", [-2.25, -1.8, 2.25, 1.8]),
    ("SOD123", [-0.9, -1.4, 0.9, 1.4]),
    ("SOIC28", [-3.75, -9.1, 3.75, 9.1]),
    ("SOIC8", [-1.95, -2.5, 1.95, 2.5]),
    ("SOIC8_485", [-1.95, -2.45, 1.95, 2.45]),
    ("SOT223", [-3.25, -1.75, 3.25, 1.75]),
    ("SRN6045", [-3.0, -3.0, 3.0, 3.0]),
    ("TANT_A", [-1.6, -0.8, 1.6, 0.8]),
    ("TPSM33615", [-1.75, -2.25, 1.75, 2.25]),
    ("TSSOP16", [-2.2, -2.5, 2.2, 2.5]),
    ("TSSOP20", [-2.2, -3.25, 2.2, 3.25]),
    ("VSON10_3x3", [-1.5, -1.5, 1.5, 1.5]),
    ("XTAL_3225", [-1.6, -1.25, 1.6, 1.25]),
];

/// Stand on sockets or hang above the board: only their legs count.
const ABOVE: [&str; 2] = ["PICO_SOCKET", "ONPOW_GQ16F"];

/// Left, lower, right and upper edge.
type Edges = [f64; 4];

fn apart(a: &Edges, b: &Edges) -> f64 {
    let x = (a[0] - b[2]).max(b[0] - a[2]).max(0.0);
    let y = (a[1] - b[3]).max(b[1] - a[3]).max(0.0);
    x.hypot(y)
}

fn around(x: f64, y: f64, (w, h): (f64, f64)) -> Edges {
    [x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0]
}

/// The body as it lies on its board. None: a small part, the sockets of the Pico or a button.
fn body(p: &Part) -> Result<Option<Edges>, Error> {
    let Some((_, [x0, y0, x1, y1])) = BODY.iter().find(|b| b.0 == p.fp) else {
        return Ok(None);
    };
    let (c, s) = right_angle(p.angle)?;
    let k = if p.front { 1.0 } else { -1.0 };
    let turn = |u: f64, v: f64| (p.x + k * (c * u - s * v), p.y + s * u + c * v);
    let (a, b) = (turn(*x0, *y0), turn(*x1, *y1));
    Ok(Some([
        a.0.min(b.0),
        a.1.min(b.1),
        a.0.max(b.0),
        a.1.max(b.1),
    ]))
}

fn two(v: f64) -> f64 {
    super::kicad::round(v, 2)
}

fn joints(b: &Board) -> Vec<(f64, f64, String, String)> {
    let pads = b
        .parts
        .iter()
        .flat_map(|p| p.pads.iter().map(move |pad| (p, pad)));
    let pads: Vec<_> = pads.filter(|p| p.1.kind.through()).collect();
    let mut out = vec![];
    for (i, (p, a)) in pads.iter().enumerate() {
        for (q, c) in &pads[i + 1..] {
            let d = (a.x - c.x).hypot(a.y - c.y);
            let gap = d - a.kind.size().1 / 2.0 - c.kind.size().1 / 2.0;
            if p.reference != q.reference && (d < 3.0 || gap < 0.8) {
                let label = |p: &Part, number: &str| format!("{}.{number}", p.reference);
                out.push((two(d), two(gap), label(p, &a.number), label(q, &c.number)));
            }
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out.truncate(12);
    out
}

/// Nothing under or inside another part.
fn overlaps(b: &Board) -> Result<Vec<String>, Error> {
    let mut out = vec![];
    for p in &b.parts {
        let above = |p: &Part| ABOVE.contains(&p.fp.as_str());
        let Some(k) = body(p)?.filter(|_| !above(p)) else {
            continue;
        };
        for c in b.parts.iter().filter(|c| c.reference != p.reference) {
            for pad in &c.pads {
                let through = pad.kind.through();
                // A round pad is as wide as high here.
                let size = if through {
                    (pad.kind.size().1, pad.kind.size().1)
                } else {
                    pad.kind.size()
                };
                let e = around(pad.x, pad.y, size);
                let inside = e[2] > k[0] + 0.01
                    && e[0] < k[2] - 0.01
                    && e[3] > k[1] + 0.01
                    && e[1] < k[3] - 0.01;
                if inside && (through || c.front == p.front) {
                    out.push(format!(
                        "{}.{} under {}",
                        c.reference, pad.number, p.reference
                    ));
                }
            }
            let other =
                body(c)?.filter(|_| !above(c) && c.front == p.front && p.reference < c.reference);
            if other.is_some_and(|j| j[2] > k[0] && j[0] < k[2] && j[3] > k[1] && j[1] < k[3]) {
                out.push(format!("{} and {} overlap", p.reference, c.reference));
            }
        }
        for (x, y, _) in &b.holes {
            if apart(&k, &[*x, *y, *x, *y]) < 1.95 {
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
        for v in &small[i + 1..] {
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

/// Parts closer than 1 mm, bodies and pads together: only where the legs of a chip force it. Nothing counts that stands
/// under the Pico.
fn close(b: &Board) -> Result<Vec<(f64, String, String)>, Error> {
    let mut all: Vec<(&Part, Edges)> = vec![];
    for p in &b.parts {
        let mut e =
            body(p)?.unwrap_or([f64::INFINITY, f64::INFINITY, -f64::INFINITY, -f64::INFINITY]);
        for pad in &p.pads {
            let [x0, y0, x1, y1] = around(pad.x, pad.y, pad.kind.size());
            e = [e[0].min(x0), e[1].min(y0), e[2].max(x1), e[3].max(y1)];
        }
        all.push((p, e));
    }
    let pico = all.iter().find(|a| a.0.reference == "A1").map(|a| a.1);
    let under = |e: &Edges| {
        let (x, y) = ((e[0] + e[2]) / 2.0, (e[1] + e[3]) / 2.0);
        pico.is_some_and(|p| p[0] < x && x < p[2] && p[1] < y && y < p[3])
    };
    let mut out = vec![];
    for (p, e) in &all {
        for (q, f) in &all {
            let (a, c) = (&p.reference, &q.reference);
            let with_pico = a == "A1" || c == "A1";
            if a >= c || p.front != q.front || (with_pico && (under(e) || under(f))) {
                continue;
            }
            let gap = two(apart(e, f));
            if gap < 0.995 {
                out.push((gap, a.clone(), c.clone()));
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
            for (x, y, _) in &b.holes {
                if apart(&around(pad.x, pad.y, pad.kind.size()), &[*x, *y, *x, *y]) < 3.0 {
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
