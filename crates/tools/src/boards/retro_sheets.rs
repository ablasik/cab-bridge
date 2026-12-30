//! Where each part stands on the sheets of `retro`. Places in steps of 2.54 mm from the upper left corner, y down.

use std::collections::HashSet;

use super::kicad::Name;
use geo::Coord;

use super::retro::{
    Align, Cell, Label, Paper, Pen, Pin, SMALL, Sheet, Style, Symbol, TEXT, Way, cell, font, label,
    pin, row, xy,
};
use crate::Error;

pub const NAMES: [Name; 5] = [Name::Main, Name::Lever, Name::Panel, Name::Knobs, Name::Lid];

pub fn sheet(name: Name, many: &HashSet<String>) -> Result<Sheet, Error> {
    match name {
        Name::Main => main(many),
        Name::Lever => lever(many),
        Name::Panel => panel(many),
        Name::Knobs => knobs(many),
        Name::Lid => lid(many),
    }
}

// ---------------------------------------------------------------- the symbols

/// A part with two leads and how it is drawn.
struct TwoLeads<'a> {
    r: &'a str,
    at: Cell,
    /// Pin on top or left, then the other one.
    leads: [&'a str; 2],
    upright: bool,
    pen: Pen,
    place: Option<Label>,
    /// With its value.
    show: bool,
}

/// How a part with two leads lies, and which of its pins is on top or left.
#[derive(Clone, Copy)]
enum Lie {
    V(&'static str),
    H(&'static str),
}
use Lie::{H, V};

impl Lie {
    fn upright(self) -> bool {
        matches!(self, V(_))
    }

    fn top(self) -> &'static str {
        match self {
            V(top) | H(top) => top,
        }
    }
}

/// A diode on the sheet: its kind, and where its reference stands if not as usual.
#[derive(Clone, Copy)]
struct Diode {
    kind: Junction,
    place: Option<Label>,
}

impl Diode {
    const PLAIN: Self = Self::of(Junction::Plain);
    const LED: Self = Self::of(Junction::Led);
    const BREAKDOWN: Self = Self::of(Junction::Breakdown);
    const SCHOTTKY: Self = Self::of(Junction::Schottky);

    const fn of(kind: Junction) -> Self {
        Self { kind, place: None }
    }

    fn placed(self, place: Label) -> Self {
        Self {
            place: Some(place),
            ..self
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Junction {
    Plain,
    Led,
    /// Made to break down at its voltage.
    Breakdown,
    Schottky,
}

/// A lead of a chip or a terminal: what it is called and its pin numbers.
struct LeadName<'a> {
    name: String,
    numbers: &'a str,
}

/// The terminals of a plug: each "name=1+2", "1" or "" for a gap, the side the leads leave on and the width.
struct Strip<'a> {
    rows: &'a [&'a str],
    way: Way,
    width: i32,
}

/// The sides of a chip: each a list of "name=1+2", "1" or "" for a gap.
#[derive(Default)]
struct Chip<'a> {
    l: &'a [&'a str],
    r: &'a [&'a str],
    t: &'a [&'a str],
    b: &'a [&'a str],
    h: i32,
    label: Option<Label>,
    /// Without the value next to the reference.
    bare: bool,
}

fn d<T: Default>() -> T {
    T::default()
}

/// Swaps the axes for a part that stands: u runs along the part.
fn turn(upright: bool) -> impl Fn(f64, f64) -> Coord {
    move |u, v| if upright { xy(v, u) } else { xy(u, v) }
}

/// The height of a body that holds so many leads, one below the other.
fn rows_high(leads: usize) -> i32 {
    std::iter::repeat_n(2, leads).sum()
}

/// How long a lead must be to fit the numbers beside it.
fn lead(least: i32, numbers: &str) -> i32 {
    let chars = numbers.chars().count() as f64;
    least.max((chars * SMALL * 0.95 / 2.54 + 0.4).ceil() as i32)
}

fn numbers(pen: &mut Pen, pins: &[Pin], lead: f64) {
    for p in pins {
        let (x, y, way) = (f64::from(p.x), f64::from(p.y), p.way);
        let shown = p.numbers.replace('+', ",");
        match way {
            Way::Right | Way::Left => {
                let dx = if way == Way::Right { 1.0 } else { -1.0 };
                pen.text(
                    xy(x - dx * lead / 2.0, y - 0.38),
                    &shown,
                    font(SMALL, Align::Middle),
                );
            }
            Way::Down | Way::Up => {
                let dy = if way == Way::Down { 1.0 } else { -1.0 };
                pen.text(
                    xy(x - 0.38, y - dy * lead / 2.0),
                    &shown,
                    font(SMALL, Align::Middle).turned(),
                );
            }
        }
    }
}

/// The triangle of a diode, pointing the way m.
fn triangle(p: &mut Pen, t: impl Fn(f64, f64) -> Coord, m: f64) {
    let points = [(-0.5, -0.6), (0.5, 0.0), (-0.5, 0.6), (-0.5, -0.6)];
    p.styled(&points.map(|(u, v)| t(u * m, v)), 0.25, Style::Filled);
}

fn channel(p: &mut Pen, at: impl Fn(f64) -> [Coord; 2]) {
    for (a, b) in [(-1.05, -0.55), (-0.25, 0.25), (0.55, 1.05)] {
        let [from, _] = at(a);
        let [_, to] = at(b);
        p.wide(&[from, to], 0.45);
    }
}

impl Sheet {
    /// A part with two leads: its pins at both ends, its body in the middle.
    fn two(&mut self, part: TwoLeads) {
        let TwoLeads {
            r,
            at,
            leads: [a, b],
            upright,
            pen,
            place,
            show,
        } = part;
        let pins = if upright {
            [pin(a, 0, -2, Way::Up), pin(b, 0, 2, Way::Down)]
        } else {
            [pin(a, -2, 0, Way::Left), pin(b, 2, 0, Way::Right)]
        };
        let (body, usual) = if upright {
            ([-0.5, -1.0, 0.5, 1.0], label(1.0, -0.95, Align::Left))
        } else {
            ([-1.0, -0.5, 1.0, 0.5], row(0.0, -1.2))
        };
        let symbol = Symbol {
            pen,
            pins: &pins,
            body,
            label: place.or(Some(usual)),
        };
        self.unit(r, at, symbol, show);
    }

    /// Which lead is on top or left: the supply above, ground below.
    fn ends(&mut self, r: &str, lie: Lie) -> [String; 2] {
        let a = lie.top().to_owned();
        let b = self.other(r, &a);
        if lie.upright() {
            let (top, bottom) = (self.net_of(r, &a), self.net_of(r, &b));
            let supply = |s: &Self, n: &str| n != "GND" && s.is_flag(n);
            if top == "GND" || supply(self, &bottom) && bottom != top && !self.is_flag(&top) {
                return [b, a];
            }
        }
        [a, b]
    }

    fn resistor(&mut self, r: &str, at: Cell, upright: bool, leads: [&str; 2]) {
        let t = turn(upright);
        let mut p = Pen::default();
        p.line(&[t(-2.0, 0.0), t(-1.0, 0.0)]);
        p.line(&[t(1.0, 0.0), t(2.0, 0.0)]);
        let body = [
            (-1.0, -0.38),
            (1.0, -0.38),
            (1.0, 0.38),
            (-1.0, 0.38),
            (-1.0, -0.38),
        ];
        p.line(&body.map(|(u, v)| t(u, v)));
        self.two(TwoLeads {
            r,
            at,
            leads,
            upright,
            pen: p,
            place: None,
            show: true,
        });
    }

    fn r(&mut self, r: &str, x: i32, y: i32, lie: Lie) {
        let [a, b] = self.ends(r, lie);
        self.resistor(r, cell(x, y), lie.upright(), [&a, &b]);
    }

    /// One resistor of a network, upright.
    fn r_pins(&mut self, r: &str, at: Cell, leads: [&str; 2]) {
        self.resistor(r, at, true, leads);
    }

    fn fuse(&mut self, r: &str, x: i32, y: i32, lie: Lie) {
        let at = cell(x, y);
        let [a, b] = self.ends(r, lie);
        let t = turn(lie.upright());
        let mut p = Pen::default();
        p.line(&[t(-2.0, 0.0), t(2.0, 0.0)]);
        let body = [
            (-1.0, -0.38),
            (1.0, -0.38),
            (1.0, 0.38),
            (-1.0, 0.38),
            (-1.0, -0.38),
        ];
        p.line(&body.map(|(u, v)| t(u, v)));
        self.two(TwoLeads {
            r,
            at,
            leads: [&a, &b],
            upright: lie.upright(),
            pen: p,
            place: None,
            show: true,
        });
    }

    fn capacitor(&mut self, r: &str, at: Cell, lie: Lie, plus: bool) {
        let [a, b] = self.ends(r, lie);
        let t = turn(lie.upright());
        let mut p = Pen::default();
        p.line(&[t(-2.0, 0.0), t(-0.3, 0.0)]);
        p.line(&[t(0.3, 0.0), t(2.0, 0.0)]);
        if plus {
            let can = [
                (-0.3, -0.8),
                (-0.3, 0.8),
                (-0.02, 0.8),
                (-0.02, -0.8),
                (-0.3, -0.8),
            ];
            p.line(&can.map(|(u, v)| t(u, v)));
            p.wide(&[t(0.3, -0.8), t(0.3, 0.8)], 0.5);
            p.text(t(-0.85, -0.6), "+", font(TEXT, Align::Middle));
        } else {
            p.wide(&[t(-0.25, -0.8), t(-0.25, 0.8)], 0.5);
            p.wide(&[t(0.25, -0.8), t(0.25, 0.8)], 0.5);
        }
        self.two(TwoLeads {
            r,
            at,
            leads: [&a, &b],
            upright: lie.upright(),
            pen: p,
            place: None,
            show: true,
        });
    }

    fn c(&mut self, r: &str, x: i32, y: i32, lie: Lie) {
        self.capacitor(r, cell(x, y), lie, false);
    }

    fn coil(&mut self, r: &str, x: i32, y: i32) {
        let mut p = Pen::default();
        p.line(&[xy(-2.0, 0.0), xy(-1.6, 0.0)]);
        p.line(&[xy(1.6, 0.0), xy(2.0, 0.0)]);
        p.coil(-1.6, 0.0, 4, false);
        self.two(TwoLeads {
            r,
            at: cell(x, y),
            leads: ["1", "2"],
            upright: false,
            pen: p,
            place: None,
            show: true,
        });
    }

    /// `way`: where the current flows.
    fn diode(&mut self, r: &str, at: Cell, way: Way, Diode { kind, place }: Diode) {
        let (k, a) = (self.number_of(r, "K"), self.number_of(r, "A"));
        let s = if matches!(way, Way::Down | Way::Right) {
            1.0
        } else {
            -1.0
        };
        let upright = way.upright();
        let t = turn(upright);
        let mut p = Pen::default();
        p.line(&[t(-2.0, 0.0), t(2.0, 0.0)]);
        triangle(&mut p, &t, s);
        let mut bar = vec![(0.5, -0.65), (0.5, 0.65)];
        if kind == Junction::Breakdown {
            bar.insert(0, (0.2, -0.65));
        }
        if kind == Junction::Schottky {
            bar.splice(0..0, [(0.2, -0.4), (0.2, -0.65)]);
            bar.extend([(0.8, 0.65), (0.8, 0.4)]);
        }
        let bar: Vec<_> = bar.iter().map(|&(u, v)| t(u * s, v)).collect();
        p.wide(&bar, 0.4);
        if kind == Junction::Led {
            p.ring(0.0, 0.0, 1.15);
            for o in [-0.45, 0.25] {
                let (from, to) = (t(o, -1.0), t(o + 0.7, -1.9));
                p.wide(&[from, to], 0.15);
                p.arrow(to, xy(to.x - from.x, to.y - from.y), 0.28);
            }
        }
        let (first, last) = if s > 0.0 { (a, k) } else { (k, a) };
        let far = if upright {
            label(1.5, -0.95, Align::Left)
        } else {
            row(0.0, 1.8)
        };
        let place = place.or_else(|| (kind == Junction::Led).then_some(far));
        self.two(TwoLeads {
            r,
            at,
            leads: [&first, &last],
            upright,
            pen: p,
            place,
            show: true,
        });
    }

    /// An N transistor in its bulb, gate on the left, drain on top. Leads 3 steps from the middle.
    fn fet(&mut self, r: &str, x: i32, y: i32, [g, d, s]: [&str; 3]) {
        let mut p = Pen::default();
        p.ring(-0.2, 0.0, 1.75);
        p.line(&[xy(-3.0, 0.0), xy(-1.1, 0.0)]);
        p.line(&[xy(-1.1, -0.9), xy(-1.1, 0.9)]);
        channel(&mut p, |a| [xy(-0.75, a); 2]);
        p.line(&[xy(0.0, -3.0), xy(0.0, -0.8), xy(-0.75, -0.8)]);
        p.line(&[xy(-0.75, 0.0), xy(0.0, 0.0), xy(0.0, 3.0)]);
        p.line(&[xy(-0.75, 0.8), xy(0.0, 0.8)]);
        p.arrow(xy(-0.7, 0.0), xy(-1.0, 0.0), 0.45);
        let pins = [
            pin(g, -3, 0, Way::Left),
            pin(d, 0, -3, Way::Up),
            pin(s, 0, 3, Way::Down),
        ];
        let symbol = Symbol {
            pen: p,
            pins: &pins,
            body: [-1.8, -1.9, 1.5, 1.9],
            label: Some(label(1.8, -0.9, Align::Left)),
        };
        self.unit(r, cell(x, y), symbol, true);
    }

    fn contact(&mut self, r: &str, at: Cell, leads: [&str; 2], label: Label) {
        let mut p = Pen::default();
        p.line(&[xy(-2.0, 0.0), xy(-0.9, 0.0)]);
        p.line(&[xy(0.9, 0.0), xy(2.0, 0.0)]);
        p.ring(-0.75, 0.0, 0.15);
        p.ring(0.75, 0.0, 0.15);
        p.line(&[xy(-0.65, -0.1), xy(0.75, -0.75)]);
        self.two(TwoLeads {
            r,
            at,
            leads,
            upright: false,
            pen: p,
            place: Some(label),
            show: true,
        });
    }

    /// The lamp in a button, with lead `a` on the left.
    fn lamp(&mut self, r: &str, at: Cell, leads: [&str; 2]) {
        let m = if self.name_of(r, leads[0]) == "LED+" {
            1.0
        } else {
            -1.0
        };
        let mut p = Pen::default();
        p.line(&[xy(-2.0, 0.0), xy(2.0, 0.0)]);
        triangle(&mut p, turn(false), m);
        p.wide(&[xy(0.5 * m, -0.65), xy(0.5 * m, 0.65)], 0.4);
        p.ring(0.0, 0.0, 1.15);
        self.two(TwoLeads {
            r,
            at,
            leads,
            upright: false,
            pen: p,
            place: Some(row(0.0, -1.8)),
            show: false,
        });
        let text = self.value_of(r);
        let below = xy(f64::from(at.x), f64::from(at.y) + 1.9);
        self.note(below, &text, font(TEXT, Align::Middle));
    }

    /// A P transistor lying in a supply line, the supply comes from the left.
    fn passes(&mut self, r: &str, x: i32, y: i32, [s, d, g]: [&str; 3]) {
        let mut p = Pen::default();
        p.ring(0.0, 0.3, 1.75);
        p.line(&[xy(-3.0, 0.0), xy(-0.8, 0.0), xy(-0.8, 0.55)]);
        p.line(&[xy(3.0, 0.0), xy(0.8, 0.0), xy(0.8, 0.55)]);
        p.line(&[xy(0.0, 0.55), xy(0.0, 0.0), xy(-0.8, 0.0)]);
        channel(&mut p, |a| [xy(a, 0.55); 2]);
        p.line(&[xy(-0.9, 0.95), xy(0.9, 0.95)]);
        p.line(&[xy(0.0, 0.95), xy(0.0, 4.0)]);
        p.arrow(xy(0.0, 0.05), xy(0.0, -1.0), 0.45);
        let pins = [
            pin(s, -3, 0, Way::Left),
            pin(d, 3, 0, Way::Right),
            pin(g, 0, 4, Way::Down),
        ];
        numbers(&mut p, &pins, 1.6);
        let symbol = Symbol {
            pen: p,
            pins: &pins,
            body: [-1.8, -1.0, 1.8, 2.0],
            label: Some(label(0.0, -3.2, Align::Middle)),
        };
        self.unit(r, cell(x, y), symbol, true);
    }

    /// Two lines in, their difference out.
    fn receiver(&mut self, r: &str, at: Cell, [a, b, out]: [&str; 3]) {
        let mut p = Pen::default();
        p.line(&[xy(-1.5, -2.5), xy(2.0, 0.0), xy(-1.5, 2.5), xy(-1.5, -2.5)]);
        let pins = [
            pin(a, -3, -1, Way::Left),
            pin(b, -3, 1, Way::Left),
            pin(out, 4, 0, Way::Right),
        ];
        p.line(&[xy(-3.0, -1.0), xy(-1.5, -1.0)]);
        p.line(&[xy(-3.0, 1.0), xy(-1.5, 1.0)]);
        p.line(&[xy(2.0, 0.0), xy(4.0, 0.0)]);
        p.text(xy(-1.2, -1.0), "+", font(SMALL, Align::Left));
        p.text(xy(-1.2, 1.0), "-", font(SMALL, Align::Left));
        numbers(&mut p, &pins, 1.5);
        let symbol = Symbol {
            pen: p,
            pins: &pins,
            body: [-1.5, -2.5, 2.0, 2.5],
            label: Some(label(0.3, -2.4, Align::Left)),
        };
        self.unit(r, at, symbol, false);
    }

    /// The plates left and right, the case to ground.
    fn crystal(&mut self, r: &str, at: Cell, [a, b, case]: [&str; 3]) {
        let mut p = Pen::default();
        p.line(&[xy(-3.0, 0.0), xy(-0.7, 0.0)]);
        p.line(&[xy(3.0, 0.0), xy(0.7, 0.0)]);
        p.wide(&[xy(-0.7, -0.9), xy(-0.7, 0.9)], 0.45);
        p.wide(&[xy(0.7, -0.9), xy(0.7, 0.9)], 0.45);
        p.rect([-0.35, -1.0, 0.35, 1.0], 0.25, Style::Solid);
        p.rect([-1.6, -1.6, 1.6, 1.6], 0.25, Style::Dashed);
        p.line(&[xy(0.0, 1.6), xy(0.0, 3.0)]);
        let pins = [
            pin(a, -3, 0, Way::Left),
            pin(b, 3, 0, Way::Right),
            pin(case, 0, 3, Way::Down),
        ];
        let symbol = Symbol {
            pen: p,
            pins: &pins,
            body: [-1.6, -1.6, 1.6, 1.6],
            label: Some(row(0.0, -2.3)),
        };
        self.unit(r, at, symbol, true);
    }

    /// A contact that presses on a test point.
    fn spring(&mut self, r: &str, x: i32, y: i32) {
        let mut p = Pen::default();
        p.line(&[xy(-2.0, 0.0), xy(-0.4, 0.0)]);
        p.dot(0.0, 0.0, 0.4);
        let pins = [pin("1", -2, 0, Way::Left)];
        let symbol = Symbol {
            pen: p,
            pins: &pins,
            body: [0.0; 4],
            label: Some(label(1.0, -0.4, Align::Left)),
        };
        self.unit(r, cell(x, y), symbol, true);
    }

    /// A Schmitt trigger.
    fn buffer(&mut self, r: &str, at: Cell, [a, b]: [&str; 2]) {
        let mut p = Pen::default();
        p.line(&[xy(-3.0, 0.0), xy(-1.5, 0.0)]);
        p.line(&[xy(1.5, 0.0), xy(3.0, 0.0)]);
        p.line(&[xy(-1.5, -1.5), xy(1.5, 0.0), xy(-1.5, 1.5), xy(-1.5, -1.5)]);
        let step = [
            xy(-1.1, 0.35),
            xy(-0.55, 0.35),
            xy(-0.55, -0.35),
            xy(-0.1, -0.35),
        ];
        p.wide(&step, 0.2);
        p.wide(&[xy(-0.8, 0.35), xy(-0.8, -0.35), xy(-0.55, -0.35)], 0.2);
        let pins = [pin(a, -3, 0, Way::Left), pin(b, 3, 0, Way::Right)];
        numbers(&mut p, &pins, 1.5);
        let symbol = Symbol {
            pen: p,
            pins: &pins,
            body: [-1.5, -1.2, 1.5, 1.2],
            label: Some(label(0.0, -2.2, Align::Middle)),
        };
        self.unit(r, at, symbol, false);
    }

    /// Upper left corner at `at`.
    fn chip(&mut self, r: &str, at: Cell, w: i32, c: &Chip) {
        let h = match c.h {
            0 => rows_high(c.l.len().max(c.r.len())),
            h => h,
        };
        let (mut pen, mut pins) = (Pen::default(), vec![]);
        pen.rect([0.0, 0.0, f64::from(w), f64::from(h)], 0.35, Style::Solid);
        for (way, side) in [
            (Way::Left, c.l),
            (Way::Right, c.r),
            (Way::Up, c.t),
            (Way::Down, c.b),
        ] {
            let step = way.step();
            let (dx, dy) = (step.x, step.y);
            for (i, item) in (0..).zip(side) {
                if item.is_empty() {
                    continue;
                }
                let LeadName {
                    name,
                    numbers: numbers_,
                } = self.lead_name(r, item);
                let along = i * 2 + 1;
                let px = if dy != 0 {
                    along
                } else if dx > 0 {
                    w
                } else {
                    0
                };
                let py = if dx != 0 {
                    along
                } else if dy > 0 {
                    h
                } else {
                    0
                };
                let wide = lead(2, numbers_);
                let (fx, fy) = (f64::from(px), f64::from(py));
                let end = cell(px + dx * wide, py + dy * wide);
                pen.line(&[xy(fx, fy), xy(f64::from(end.x), f64::from(end.y))]);
                let pin = pin(numbers_, end.x, end.y, way);
                numbers(&mut pen, std::slice::from_ref(&pin), f64::from(wide));
                pins.push(pin);
                if dx != 0 {
                    let to = if dx > 0 { Align::Right } else { Align::Left };
                    pen.text(xy(fx - f64::from(dx) * 0.4, fy), &name, font(SMALL, to));
                } else {
                    let to = if dy > 0 { Align::Left } else { Align::Right };
                    let place = xy(fx, fy - f64::from(dy) * 0.4);
                    pen.text(place, &name, font(SMALL, to).turned());
                }
            }
        }
        let usual = if c.t.is_empty() {
            label(0.0, -2.3, Align::Left)
        } else {
            label(f64::from(w) + 0.6, 0.3, Align::Left)
        };
        let symbol = Symbol {
            pen,
            pins: &pins,
            body: [0.0, 0.0, f64::from(w), f64::from(h)],
            label: c.label.or(Some(usual)),
        };
        self.unit(r, at, symbol, !c.bare);
    }

    /// What a lead of a chip is called, and its pin numbers, from "name=1+2" or "1".
    fn lead_name<'a>(&mut self, r: &str, item: &'a str) -> LeadName<'a> {
        let (name, numbers_) = item.rsplit_once('=').unwrap_or(("", item));
        let mut name = name.to_owned();
        if name.is_empty() {
            let number = numbers_.split('+').next().unwrap_or_default();
            name = self.name_of(r, number);
        }
        // what the lead is for says more than its number
        let port = ["GPIO", "GP", "AIN"].iter().any(|p| {
            let rest = name.strip_prefix(p);
            rest.is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
        });
        if port {
            let net = self.net_of(r, numbers_);
            net.strip_prefix('/').unwrap_or(&net).clone_into(&mut name);
        }
        LeadName {
            name,
            numbers: numbers_,
        }
    }

    /// Terminals in a column, x, y: upper corner on the side of the leads.
    fn plug(&mut self, r: &str, at: Cell, strip: &Strip) {
        let &Strip {
            rows,
            way,
            width: w,
        } = strip;
        let m = if way == Way::Right { 1 } else { -1 };
        let fm = f64::from(m);
        let (mut pen, mut pins) = (Pen::default(), vec![]);
        for (i, item) in (0..).zip(rows) {
            if item.is_empty() {
                continue;
            }
            let (name, numbers_) = item.rsplit_once('=').unwrap_or(("", item));
            let mut name = name.to_owned();
            if name.is_empty() {
                let number = numbers_.split('+').next().unwrap_or_default();
                name = self.name_of(r, number);
            }
            let yy = i * 2 + 1;
            let fy = f64::from(yy);
            let wide = lead(2, numbers_);
            pen.ring(-0.6 * fm, fy, 0.3);
            pen.line(&[xy(-0.3 * fm, fy), xy(f64::from(wide * m), fy)]);
            let to = if m > 0 { Align::Right } else { Align::Left };
            pen.text(xy(-1.3 * fm, fy), &name, font(SMALL, to));
            let pin = pin(numbers_, wide * m, yy, way);
            numbers(&mut pen, std::slice::from_ref(&pin), f64::from(wide));
            pins.push(pin);
        }
        let (h, w) = (f64::from(rows_high(rows.len())), f64::from(w));
        pen.rect([-w * fm, 0.0, 0.0, h], 0.25, Style::Dashed);
        let body = if m > 0 {
            [-w, 0.0, 0.0, h]
        } else {
            [0.0, 0.0, w, h]
        };
        let place = Some(label(body[0], -2.3, Align::Left));
        let symbol = Symbol {
            pen,
            pins: &pins,
            body,
            label: place,
        };
        self.unit(r, at, symbol, true);
    }

    /// A dashed frame around parts.
    fn frame(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let area = [x0, y0, x1, y1].map(f64::from);
        self.decor().rect(area, 0.2, Style::Dashed);
    }
}

// ---------------------------------------------------------------- the sheets

#[rustfmt::skip]
fn lid(many: &HashSet<String>) -> Result<Sheet, Error> {
    let mut s = Sheet::new(Name::Lid, Paper::A4, &["+12V"], many)?;
    for (i, r) in (0..).zip(["SW1", "SW2", "SW3"]) {
        let y = 15 + i * 18;
        s.contact(r, cell(28, y), ["2", "1"], row(0.0, -1.8));
        s.lamp(r, cell(28, y + 8), ["3", "4"]);
        s.frame(18, y - 5, 38, y + 11);
    }
    let rows = ["3", "", "", "", "6", "", "", "", "", "2", "", "", "", "5", "", "", "", "", "1", "", "", "", "4", "", "8", "7"];
    s.plug("J1", cell(78, 14), &Strip { rows: &rows, way: Way::Left, width: 8 });
    Ok(s)
}

/// Three contacts of a knob on one common line.
#[rustfmt::skip]
fn encoder(s: &mut Sheet, r: &str, at: Cell, [a, b, push]: [&str; 3], common: &str) {
    let (mut p, mut pins) = (Pen::default(), vec![]);
    for (row, (number, name)) in (0..).zip([(a, "A"), (b, "B"), (push, "push")]) {
        let v = f64::from(row * 6);
        p.ring(1.0, v, 0.15);
        p.ring(-1.0, v, 0.15);
        p.line(&[xy(-0.9, -0.1 + v), xy(1.0, -0.8 + v)]);
        p.line(&[xy(1.15, v), xy(5.0, v)]);
        p.line(&[xy(-1.15, v), xy(-3.0, v)]);
        p.text(xy(0.0, v + 1.1), name, font(1.3, Align::Middle));
        pins.push(pin(number, 5, row * 6, Way::Right));
    }
    p.line(&[xy(-3.0, 0.0), xy(-3.0, 17.0)]);
    for v in [6.0, 12.0] {
        p.dot(-3.0, v, 0.2);
    }
    p.rect([-4.0, -2.5, 3.0, 15.0], 0.25, Style::Dashed);
    numbers(&mut p, &pins, 2.0);
    p.text(xy(-2.6, 16.0), &common.replace('+', ","), font(1.3, Align::Left));
    pins.push(pin(common, -3, 17, Way::Down));
    let body = [-4.0, -2.0, 3.0, 15.0];
    let symbol = Symbol { pen: p, pins: &pins, body, label: Some(label(-4.0, -4.8, Align::Left)) };
    s.unit(r, at, symbol, true);
}

#[rustfmt::skip]
fn knobs(many: &HashSet<String>) -> Result<Sheet, Error> {
    let mut s = Sheet::new(Name::Knobs, Paper::A3, &["+3V3"], many)?;
    s.head(10, 8, "Display");
    let rows = ["1", "GND=2+4+16", "", "3", "", "", "5", "", "", "6", "7", "8", "9"];
    s.plug("J1", cell(22, 14), &Strip { rows: &rows, way: Way::Right, width: 9 });
    s.buffer("U1", cell(42, 21), ["1", "6"]);
    s.buffer("U1", cell(42, 27), ["3", "4"]);
    s.r("R1", 54, 21, H("2"));
    s.r("R2", 54, 27, H("2"));
    let rows = ["1", "2", "", "3", "", "", "4", "", "", "5", "6", "7", "8"];
    s.plug("J2", cell(74, 14), &Strip { rows: &rows, way: Way::Left, width: 9 });
    s.chip("U1", cell(100, 20), 5, &Chip { t: &["", "5"], b: &["", "2"], h: 5, bare: true, ..d() });
    s.c("C1", 112, 22, V("1"));
    s.c("C2", 120, 22, V("1"));
    s.r("R71", 136, 18, V("1"));
    s.diode("D11", cell(136, 25), Way::Down, Diode::LED);
    s.head(98, 12, "Supply");
    s.head(10, 50, "Knobs");
    for (r, y, n) in [("SW1", 62, 1), ("SW2", 90, 2)] {
        encoder(&mut s, r, cell(22, y), ["1", "3", "4"], "2+5+6+7");
        for i in 0..3 {
            let yy = y + i * 6;
            let top = if i == 0 { "2" } else { "1" };
            s.r(&format!("R{n}{}", i + 1), 38, yy, H(top));
            s.c(&format!("C{n}{}", i + 1), 50 + 8 * (2 - i), yy + 2, V("1"));
        }
    }
    s.plug("J1", cell(96, 70), &Strip { rows: &["10", "11", "12", "", "13", "14", "15"], way: Way::Left, width: 12 });
    Ok(s)
}

/// In the order of the inputs of U1.
const PANEL: [u8; 12] = [2, 1, 6, 5, 9, 10, 11, 12, 8, 7, 4, 3];

#[rustfmt::skip]
fn panel(many: &HashSet<String>) -> Result<Sheet, Error> {
    let mut s = Sheet::new(Name::Panel, Paper::A2, &["+3V3", "+12V"], many)?;
    s.head(6, 6, "Twelve buttons");
    for (i, n) in (0..).zip(PANEL) {
        let (r, y) = (format!("SW{n}"), 16 + i * 12);
        let gnd = s.end_on(&r, "GND");
        let other = if gnd == "2" { "1" } else { "2" };
        s.contact(&r, cell(14, y), [gnd, other], row(0.0, -1.8));
        s.r(&format!("R{n}"), 25, y - 2, V("2"));
        s.c(&format!("C{}", n + 10), 32, y + 2, V("1"));
        s.r(&format!("R{}", n + 20), 42, y, H("1"));
    }
    s.head(80, 48, "Reads the buttons");
    let l = ["21", "22", "23", "24", "26", "27", "1", "2", "4", "5", "6", "7", "", "25", "28", "3", "8"];
    let r = ["VDD, RESET=9+18", "", "12", "13", "20", "", "19", "11", "14", "", "", "", "A0, A1, A2, VSS=10+15+16+17"];
    s.chip("U1", cell(80, 56), 16, &Chip { l: &l, r: &r, ..d() });
    s.c("C1", 84, 100, V("1"));
    s.c("C4", 92, 100, V("1"));
    s.head(130, 6, "Drives the lamps");
    let r = ["6", "9", "10", "11", "12", "15", "", "OUT1, OUT6=7+14"];
    let l = ["VCC, RESET, A2=4+17+20", "", "18", "19", "", "1", "", "A0, A1, A3, GND=2+3+5+8+13+16"];
    s.chip("U2", cell(140, 26), 16, &Chip { l: &l, r: &r, ..d() });
    s.c("C2", 148, 48, V("1"));
    let l = ["VCC, RESET, A0, A2=2+4+17+20", "", "18", "19", "", "1", "", "A1, A3, GND=3+5+8+13+16"];
    s.chip("U3", cell(140, 98), 16, &Chip { l: &l, r: &r, ..d() });
    s.c("C3", 148, 120, V("1"));
    s.head(196, 6, "Twelve lamps");
    for (i, n) in (0..).zip([10, 6, 2, 1, 5, 9, 12, 8, 4, 3, 7, 11]) {
        s.lamp(&format!("SW{n}"), cell(208, 16 + i * 11), ["4", "3"]);
    }
    let rows = ["1", "3", "GND=2+4+6+8", "", "7", "5", "9"];
    s.plug("J1", cell(88, 122), &Strip { rows: &rows, way: Way::Right, width: 9 });
    s.r("R71", 122, 128, V("1"));
    s.diode("D11", cell(122, 136), Way::Down, Diode::LED);
    Ok(s)
}

/// One half of a coil: its part of U1, two transistors, the resistor that measures the current.
struct Bridge {
    r: &'static str,
    high: [&'static str; 3],
    low: [&'static str; 3],
    sense: &'static str,
    boot: &'static str,
    /// BS, HS, BM, LS, CSP and CSN of U1.
    pins: [&'static str; 6],
    extra: i32,
}

#[rustfmt::skip]
fn bridge(s: &mut Sheet, at: Cell, half: &Bridge) {
    let Cell { x, y } = at;
    let &Bridge { r, high, low, sense, boot, pins: [bs, hs, bm, ls, csp, csn], extra } = half;
    let f = x + 23 + extra;
    let right = [bs, "", hs, "", "", bm, "", ls, "", csp, "", csn];
    let label = Some(label(0.0, -1.4, Align::Left));
    s.chip("U1", cell(x, y), 8, &Chip { r: &right, label, bare: true, ..d() });
    let number = bs.split_once('=').map_or(bs, |b| b.1);
    let net = s.net_of("U1", number);
    let top = s.end_on(boot, &net);
    s.c(boot, x + 13, y + 9, V(top));
    s.fet(r, f, y + 5, high);
    s.fet(r, f, y + 15, low);
    s.r(sense, f, y + 21, V("2"));
}

#[rustfmt::skip]
fn lever(many: &HashSet<String>) -> Result<Sheet, Error> {
    let mut s = Sheet::new(Name::Lever, Paper::A1, &["+3V3", "+12V"], many)?;
    lever_supplies(&mut s);
    lever_power(&mut s);
    lever_links(&mut s);
    lever_chip(&mut s);
    Ok(s)
}

/// Ribbons, fuse, supplies and the choice of the run line.
#[rustfmt::skip]
fn lever_supplies(s: &mut Sheet) {
    // supply
    s.head(10, 7, "Ribbons");
    let bus = ["1", "3", "9", "10", "5", "7", "GND=2+4+6+8"];
    s.plug("J1", cell(20, 14), &Strip { rows: &bus, way: Way::Right, width: 9 });
    s.plug("J2", cell(20, 36), &Strip { rows: &bus, way: Way::Right, width: 9 });
    s.r("R71", 42, 17, V("1"));
    s.diode("D11", cell(42, 24), Way::Down, Diode::LED);
    s.head(48, 7, "Fuse of the module, 0,5 A");
    s.c("C24", 53, 17, V("2"));
    s.r("R6", 62, 17, V("2"));
    s.r("R7", 62, 24, V("2"));
    s.chip("U6", cell(74, 14), 12, &Chip { l: &["1", "", "", "2", "", "4"], r: &["10", "", "7", "8", "", "9"], b: &["", "", "GND=3+5+6+11"], ..d() });
    s.r("R8", 101, 25, V("2"));
    s.c("C25", 93, 25, V("1"));
    s.capacitor("C27", cell(109, 17), V("1"), true);
    s.diode("D1", cell(117, 17), Way::Up, Diode::BREAKDOWN);
    s.c("C15", 125, 17, V("1"));
    s.c("C14", 133, 17, V("1"));
    s.c("C16", 141, 17, V("1"));
    s.head(154, 7, "Supplies of the motor chip");
    s.chip("U1", cell(154, 14), 16, &Chip {
            l: &["VSA, WAKE=18+19", "VS=53", "", "", "", "VCC_IO, DRV_EN=9+21", "", "14", "15"],
            r: &["17", "", "25", "23", "24", "28", "7", "54", "", "27", "", "26"],
            b: &["", "", "", "GND=8+16+55+65"],
            ..d()
        });
    s.c("C19", 144, 31, V("1"));
    s.coil("L1", 178, 15);
    s.c("C11", 178, 35, V("1"));
    for (r, x) in [
        ("C17", 188),
        ("C18", 196),
        ("C12", 204),
        ("C21", 212),
        ("C20", 220),
        ("C13", 228),
    ] {
        s.c(r, x, 38, V("1"));
    }
    s.c("C9", 236, 17, V("1"));
    s.c("C10", 246, 17, V("1"));
    s.c("C23", 256, 17, V("1"));
    s.head(264, 7, "3,3 V");
    s.chip("U5", cell(266, 14), 10, &Chip { l: &["3"], r: &["OUT, TAB=2+4"], b: &["", "", "1"], h: 5, ..d() });
    s.capacitor("C22", cell(290, 18), V("1"), true);
    s.r("R72", 302, 18, V("1"));
    s.diode("D12", cell(302, 25), Way::Down, Diode::LED);
    // which of the two run lines the module listens to
    s.contact("SW1", cell(46, 44), ["1", "4"], row(0.0, -1.8));
    s.contact("SW1", cell(46, 50), ["2", "3"], row(0.0, -1.2));
    s.r("R33", 56, 47, H("1"));
    s.c("C28", 64, 49, V("1"));
}

/// The two coils, the motor and the brake resistor.
#[rustfmt::skip]
fn lever_power(s: &mut Sheet) {
    // power stage
    s.head(10, 58, "Coil A");
    let (q14, q23) = (["2", "7+8", "1"], ["4", "5+6", "3"]);
    let pins = ["BS=52", "HS=51", "BM=50", "LS=49", "CSP=48", "CSN=47"];
    bridge(s, cell(12, 66), &Bridge { r: "Q1", high: q14, low: q23, sense: "R1", boot: "C3", pins, extra: 0 });
    let pins = ["BS=41", "HS=42", "BM=43", "LS=44", "CSP=45", "CSN=46"];
    bridge(s, cell(50, 66), &Bridge { r: "Q2", high: q23, low: q14, sense: "R2", boot: "C4", pins, extra: 0 });
    s.head(88, 58, "Coil B");
    let pins = ["BS=40", "HS=39", "BM=38", "LS=37", "CSP=36", "CSN=35"];
    bridge(s, cell(90, 66), &Bridge { r: "Q3", high: q14, low: q23, sense: "R3", boot: "C5", pins, extra: 0 });
    let pins = ["BS=29", "HS=30", "BM=31", "LS=32", "CSP=33", "CSN=34"];
    bridge(s, cell(128, 66), &Bridge { r: "Q4", high: q23, low: q14, sense: "R4", boot: "C6", pins, extra: 18 });
    s.diode("D2", cell(152, 74), Way::Up, Diode::SCHOTTKY);
    s.fet("Q8", 160, 84, ["1", "3", "2"]);
    s.plug("J4", cell(196, 74), &Strip { rows: &["1", "", "2", "", "3", "", "4"], way: Way::Left, width: 8 });
    motor(s, 213, 81);
    // brake
    s.head(228, 58, "Brake resistor");
    s.buffer("U7", cell(250, 89), ["1", "6"]);
    s.r("R41", 240, 91, V("2"));
    s.r("R44", 260, 91, V("2"));
    s.fet("Q10", 272, 89, ["1", "3", "2"]);
    s.r("R43", 272, 82, V("1"));
    s.r("R42", 272, 76, V("1"));
    s.r("R45", 272, 70, V("1"));
    s.c("C7", 284, 70, V("1"));
    s.c("C8", 294, 70, V("1"));
    s.chip("U7", cell(288, 84), 5, &Chip { t: &["", "5"], b: &["", "2"], h: 5, bare: true, ..d() });
    s.c("C36", 300, 86, V("1"));
    s.buffer("U7", cell(314, 87), ["3", "4"]);
}

/// RS-485, encoder, temperature, crystal, memory and buttons.
#[rustfmt::skip]
fn lever_links(s: &mut Sheet) {
    // control
    s.head(10, 100, "RS-485");
    s.chip("U4", cell(40, 104), 10, &Chip { l: &["6", "", "7"], r: &["1", "4", "RE, DE=2+3"], t: &["", "", "8"], b: &["", "", "5"], h: 6, label: Some(label(6.0, 7.3, Align::Left)), ..d() });
    s.c("C26", 24, 108, V("1"));
    s.r("R9", 62, 112, V("2"));
    s.r("R74", 74, 112, V("1"));
    s.diode("D14", cell(74, 119), Way::Down, Diode::LED);
    s.head(10, 122, "Encoder of the motor");
    let rows = ["1", "2", "", "3", "4", "", "", "5", "6", "", "", "7", "8"];
    s.plug("J5", cell(20, 128), &Strip { rows: &rows, way: Way::Right, width: 9 });
    s.c("C2", 34, 126, V("1"));
    s.receiver("U3", cell(58, 136), ["10", "9", "11"]);
    s.receiver("U3", cell(58, 144), ["2", "1", "3"]);
    s.receiver("U3", cell(58, 152), ["6", "7", "5"]);
    s.receiver("U3", cell(98, 134), ["14", "15", "13"]);
    s.chip("U3", cell(108, 131), 5, &Chip { t: &["", "VCC, G=4+16"], b: &["", "GND, /G=8+12"], h: 7, label: Some(label(5.6, 3.0, Align::Left)), bare: true, ..d() });
    s.c("C1", 122, 135, V("1"));
    s.head(10, 160, "Motor temperature");
    s.plug("J6", cell(20, 164), &Strip { rows: &["1", "2"], way: Way::Right, width: 9 });
    s.r("R30", 34, 167, H("1"));
    s.r("R31", 42, 169, V("2"));
    s.c("C34", 50, 169, V("2"));
    s.head(74, 160, "Crystal");
    s.crystal("Y1", cell(82, 168), ["1", "3", "2+4"]);
    s.c("C29", 74, 170, V("1"));
    s.c("C33", 90, 170, V("1"));
    s.head(74, 180, "Memory");
    let r = ["8", "", "5", "6"];
    s.chip("U8", cell(78, 186), 12, &Chip { l: &["E0-E2, WC, VSS=1+2+3+4+7"], r: &r, h: 8, ..d() });
    s.c("C35", 100, 185, V("1"));
    s.r("R26", 110, 186, V("2"));
    s.r("R27", 118, 186, V("2"));
    s.head(10, 180, "Three buttons");
    let rows = ["1", "", "", "", "", "", "2", "", "", "", "", "", "3", "", "7"];
    s.plug("J3", cell(20, 188), &Strip { rows: &rows, way: Way::Right, width: 9 });
    for i in 0..3 {
        let y = 189 + i * 12;
        s.r(&format!("R{}", 20 + i), 34, y - 2, V("2"));
        s.c(&format!("C{}", 30 + i), 42, y + 2, V("1"));
        s.r(&format!("R{}", 23 + i), 52, y, H("1"));
    }
}

/// The control side of the motor chip and the lamps of the buttons.
#[rustfmt::skip]
fn lever_chip(s: &mut Sheet) {
    s.head(146, 122, "Motor chip, control");
    let l = ["63", "62", "64", "", "12", "5", "6", "", "22", "", "61", "", "56", "57", "", "3", "4", "", "2", "10", "11"];
    let r = ["13", "", "20", "", "", "58", "", "", "", "", "", "59", "", "", "", "", "", "60", "", "", "1"];
    let above = Some(label(0.0, -1.4, Align::Left));
    s.chip("U1", cell(146, 128), 18, &Chip { l: &l, r: &r, label: above, bare: true, ..d() });
    s.r("R73", 184, 122, V("1"));
    s.diode("D13", cell(184, 128), Way::Down, Diode::LED);
    s.head(208, 122, "Lamps of the buttons and their glow");
    for (i, y) in (0..).zip([139, 151, 163]) {
        s.r(&format!("R{}", 34 + i), 200, y + 2, V("1"));
        s.fet(&format!("Q{}", 5 + i), 214, y, ["1", "3", "2"]);
        s.r(&format!("R{}", 37 + i), 232, y - 3, H("1"));
        s.diode(&format!("D{}", 3 + i), cell(242, y - 3), Way::Right, Diode::PLAIN.placed(row(0.0, -1.5)));
    }
    s.r("R40", 236, 181, V("1"));
    s.fet("Q9", 250, 179, ["1", "3", "2"]);
    let rows = ["4", "", "", "", "", "", "5", "", "", "", "", "", "6", "", "8"];
    s.plug("J3", cell(280, 130), &Strip { rows: &rows, way: Way::Left, width: 9 });
}

/// Belongs to no part of the board, as the picture tube on the diagram of a television set.
#[rustfmt::skip]
fn motor(s: &mut Sheet, x: i32, y: i32) {
    let (fx, fy) = (f64::from(x), f64::from(y));
    let p = s.decor();
    p.circle(fx, fy, 5.0, 0.35);
    p.circle(fx, fy, 1.6, 0.35);
    p.text(xy(fx, fy), "M", font(2.4, Align::Middle));
    let lead = [xy(fx - 9.0, fy - 6.0), xy(fx - 9.0, fy - 6.5), xy(fx, fy - 6.5), xy(fx, fy - 4.4)];
    p.wide(&lead, 0.2);
    p.coil(fx - 1.6, fy - 3.0, 4, false);
    p.coil(fx - 3.0, fy - 1.6, 4, true);
    s.words(xy(fx - 3.0, fy + 6.6), "stepper motor", font(TEXT, Align::Left));
    s.decor().text(xy(fx, fy + 6.6), "stepper motor", font(1.6, Align::Middle));
    s.block([fx - 5.0, fy - 5.0, fx + 5.0, fy + 5.0], "motor");
}

#[rustfmt::skip]
fn buzzer(s: &mut Sheet, r: &str, x: i32, y: i32) {
    let mut p = Pen::default();
    let pins = [pin("1", 0, -3, Way::Up), pin("2", 0, 3, Way::Down), pin("3", 4, -1, Way::Right), pin("4", 4, 1, Way::Right)];
    p.line(&[xy(0.0, -3.0), xy(0.0, 3.0)]);
    p.wide(&[xy(0.0, -1.5), xy(0.0, 1.5)], 0.5);
    p.bow([xy(0.0, -1.5), xy(1.5, 0.0), xy(0.0, 1.5)], 0.35);
    p.line(&[xy(2.0, -1.0), xy(4.0, -1.0)]);
    p.line(&[xy(2.0, 1.0), xy(4.0, 1.0)]);
    p.rect([-1.0, -2.0, 2.0, 2.0], 0.25, Style::Dashed);
    numbers(&mut p, &pins, 1.5);
    let body = [-1.0, -2.0, 2.0, 2.0];
    let symbol = Symbol { pen: p, pins: &pins, body, label: Some(label(3.0, 2.6, Align::Left)) };
    s.unit(r, cell(x, y), symbol, true);
}

/// A side of the lever modules: its driver, fuse and plug.
struct Side {
    title: &'static str,
    y: i32,
    driver: &'static str,
    cap: &'static str,
    fuse: &'static str,
    run1: &'static str,
    run2: &'static str,
    term: &'static str,
    plug: &'static str,
}

#[rustfmt::skip]
fn main(many: &HashSet<String>) -> Result<Sheet, Error> {
    let mut s = Sheet::new(Name::Main, Paper::A1, &["+3V3", "+12V"], many)?;
    main_charger(&mut s);
    main_lamps(&mut s);
    main_pico(&mut s);
    main_control(&mut s);
    main_outputs(&mut s);
    main_computer(&mut s);
    Ok(s)
}

/// From the charger to VMAIN.
#[rustfmt::skip]
fn main_charger(s: &mut Sheet) {
    // from the charger to VMAIN
    s.head(10, 7, "Charger, 20 V");
    let rows = ["VBUS=A4+B4", "", "", "", "", "", "", "", "", "", "CC1=A5", "", "CC2=B5", "", "GND=A1+B1+S1+S2+S3+S4", "", "A6", "B6", "A7", "B7", "A8", "B8"];
    s.plug("J1", cell(20, 14), &Strip { rows: &rows, way: Way::Right, width: 9 });
    s.diode("D3", cell(36, 17), Way::Up, Diode::BREAKDOWN);
    s.fuse("F1", 46, 15, H("2"));
    s.c("C15", 54, 17, V("1"));
    s.r("R3", 64, 17, V("2"));
    s.r("R4", 64, 24, V("2"));
    s.c("C16", 72, 24, V("1"));
    s.chip("D4", cell(34, 46), 6, &Chip { t: &["K1=2", "", "K2=1"], b: &["", "3"], h: 4, label: Some(label(6.6, 2.4, Align::Left)), ..d() });
    s.head(60, 30, "Asks the charger for 20 V");
    s.chip("U1", cell(64, 34), 16, &Chip {
            l: &["CC1=1+2", "CC2=4+5", "", "7", "8", "", "3", "9", "11"],
            r: &["24", "22", "18", "23", "21", "16", "", "17", "15", "19", "20", "14"],
            b: &["", "", "GND, ADDR, RESET=6+10+12+13+25"],
            ..d()
        });
    s.c("C14", 58, 57, V("1"));
    s.r("R1", 96, 27, V("1"));
    s.c("C20", 104, 33, V("1"));
    s.r("R2", 92, 39, H("1"));
    s.c("C1", 104, 47, V("1"));
    s.c("C2", 94, 51, V("1"));
    s.r("R6", 112, 33, V("2"));
    s.r("R5", 112, 17, V("2"));
    s.c("C18", 120, 17, V("2"));
    s.passes("Q2", 128, 15, ["1+2+3", "5+6+7+8", "4"]);
    s.c("C19", 136, 17, V("1"));
    s.r("R71", 144, 17, V("1"));
    s.diode("D11", cell(144, 24), Way::Down, Diode::LED);
}

/// 12 V for the lamps, their switch and fuse.
#[rustfmt::skip]
fn main_lamps(s: &mut Sheet) {
    // 12 V
    s.head(152, 7, "12 V for the lamps");
    s.c("C5", 154, 17, V("1"));
    s.c("C4", 162, 17, V("1"));
    s.r("R7", 172, 17, V("1"));
    s.r("R8", 172, 25, V("2"));
    s.c("C36", 164, 25, V("1"));
    s.chip("U3", cell(184, 14), 12, &Chip { l: &["3", "", "", "2", "", "", "8", "", "RT, GND=10+11"], r: &["4", "", "", "9", "", "5", "6", "7", "", "1"], ..d() });
    s.c("C6", 176, 34, V("1"));
    s.diode("D6", cell(190, 9), Way::Left, Diode::SCHOTTKY.placed(row(0.0, -1.5)));
    s.r("R9", 206, 17, V("1"));
    s.r("R10", 206, 25, V("2"));
    s.r("R17", 200, 38, V("1"));
    s.r("R35", 208, 38, V("2"));
    s.c("C7", 216, 17, V("1"));
    s.c("C8", 226, 17, V("1"));
    s.r("R72", 236, 17, V("1"));
    s.diode("D12", cell(236, 24), Way::Down, Diode::LED);
    s.head(248, 7, "Switch and fuse of the lamps");
    s.c("C17", 246, 17, V("1"));
    s.r("R15", 254, 31, V("1"));
    s.chip("U4", cell(280, 14), 14, &Chip { l: &["VS, DIAG_EN=2+8", "", "", "1", "", "4", "", "", "5"], r: &["7", "", "", "3"], b: &["", "", "", "GND=6+9"], ..d() });
    s.r("R36", 268, 21, H("1"));
    s.r("R18", 262, 23, V("1"));
    s.r("R16", 262, 40, V("2"));
    s.r("R14", 270, 40, V("2"));
    s.r("R20", 304, 19, V("2"));
}

/// 5 V and the Pico.
#[rustfmt::skip]
fn main_pico(s: &mut Sheet) {
    // 5 V and the Pico
    s.head(120, 48, "5 V for the Pico");
    s.c("C24", 124, 57, V("1"));
    s.c("C3", 132, 57, V("1"));
    s.chip("U2", cell(146, 54), 12, &Chip { l: &["VIN, EN=2+3", "", "", "VCC, RT=8+11", "", "10"], r: &["4", "", "", "9", "", "5", "6", "7", "1"], ..d() });
    s.c("C21", 138, 63, V("1"));
    s.r("R12", 168, 57, V("1"));
    s.r("R13", 168, 65, V("2"));
    s.c("C10", 176, 57, V("1"));
    s.c("C11", 186, 57, V("1"));
    s.diode("D5", cell(196, 57), Way::Up, Diode::BREAKDOWN);
    s.r("R73", 204, 57, V("1"));
    s.diode("D13", cell(204, 64), Way::Down, Diode::LED);
    s.diode("D1", cell(214, 55), Way::Right, Diode::SCHOTTKY);
    s.c("C60", 222, 57, V("1"));
    s.head(236, 48, "Pico, supply");
    s.chip("A1", cell(238, 54), 12, &Chip { l: &["39", "", "40", "37", "30"], r: &["3V3=36", "", "35"], b: &["", "", "GND=3+8+13+18+23+28+33+38"], label: Some(label(8.0, 11.4, Align::Left)), ..d() });
    s.c("C61", 262, 59, V("1"));
    s.r("R74", 272, 58, V("1"));
    s.diode("D14", cell(272, 65), Way::Down, Diode::LED);
}

/// Button panel, reports of the supply and the pins of the Pico.
#[rustfmt::skip]
fn main_control(s: &mut Sheet) {
    // control
    s.head(10, 84, "Button panel");
    let rows = ["1", "3", "GND=2+4+6+8", "", "9", "5", "7"];
    s.plug("J5", cell(20, 90), &Strip { rows: &rows, way: Way::Right, width: 9 });
    s.r("R21", 40, 92, V("2"));
    s.r("R22", 48, 92, V("2"));
    s.head(60, 104, "Reports of the supply");
    s.chip("U8", cell(62, 110), 14, &Chip { l: &["15", "14", "", "16", "A0-A2, GND=1+2+3+8", "", "13"], r: &["P1=5", "P3=7", "P4=9", "P0=4", "P5=10", "P2, P6-P7=6+11+12"], ..d() });
    s.r("R84", 86, 116, V("1"));
    s.c("C30", 46, 119, V("1"));
    s.head(136, 80, "Pico, control");
    let l = ["34", "", "29", "26", "27", "", "10", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "16"];
    let r = ["21", "22", "24", "", "19", "20", "", "6", "7", "5", "", "", "31", "32", "17", "25", "14", "", "12", "11", "9", "", "4", "2", "15", "", "1"];
    let above = Some(label(0.0, -2.3, Align::Left));
    s.chip("A1", cell(136, 86), 18, &Chip { l: &l, r: &r, label: above, ..d() });
}

/// Lever modules, display, knobs and buzzer.
#[rustfmt::skip]
fn main_outputs(s: &mut Sheet) {
    for side in [
        Side { title: "Lever modules, left side", y: 84, driver: "U6", cap: "C40", fuse: "F2", run1: "R50", run2: "R60", term: "R40", plug: "J2" },
        Side { title: "Lever modules, right side", y: 116, driver: "U7", cap: "C41", fuse: "F3", run1: "R51", run2: "R61", term: "R41", plug: "J7" },
    ] {
        let y = side.y;
        s.head(200, y - 4, side.title);
        s.chip(side.driver, cell(204, y + 4), 10, &Chip { l: &["4", "1", "RE, DE=2+3"], r: &["6", "", "7"], t: &["", "", "8"], b: &["", "", "5"], h: 6, label: Some(label(6.0, 7.3, Align::Left)), ..d() });
        s.c(side.cap, 192, y + 2, V("1"));
        s.r(side.term, 226, y + 7, V("1"));
        let rows = ["1", "3", "9", "", "10", "", "5", "", "7", "GND=2+4+6+8"];
        s.plug(side.plug, cell(286, y), &Strip { rows: &rows, way: Way::Left, width: 9 });
        let end = s.end_on(side.fuse, "VMAIN");
        s.fuse(side.fuse, 270, y + 1, H(end));
        s.r(side.run1, 262, y + 13, H("1"));
        s.r(side.run2, 262, y + 17, H("1"));
    }
    s.r("R23", 184, 107, V("1"));
    s.r("R24", 176, 107, V("1"));
    s.head(200, 148, "Display and knobs");
    s.r("R37", 226, 157, H("1"));
    s.r("R38", 226, 161, H("1"));
    let rows = ["1", "GND=2+4+16", "3", "", "5", "", "6", "7", "9", "", "10", "11", "12", "", "13", "14", "15", "", "8"];
    s.plug("J6", cell(286, 152), &Strip { rows: &rows, way: Way::Left, width: 12 });
    s.r("R83", 268, 189, V("2"));
    s.c("C63", 276, 193, V("1"));
    let parts = [("RN2", "8", "1"), ("RN2", "7", "2"), ("R27", "1", "2"), ("RN2", "6", "3"), ("RN2", "5", "4"), ("R30", "1", "2")];
    for (i, (r, a, b)) in (0..).zip(parts) {
        s.r_pins(r, cell(208 + 9 * i, 194), [a, b]);
    }
    s.head(222, 203, "Buzzer");
    s.r("R81", 232, 218, H("1"));
    s.r("R82", 240, 220, V("2"));
    s.fet("Q3", 252, 218, ["1", "3", "2"]);
    buzzer(s, "BZ1", 252, 209);
    s.diode("D7", cell(244, 209), Way::Up, Diode::PLAIN.placed(label(-1.0, -0.95, Align::Right)));
    s.r("R80", 262, 206, H("2"));
    s.c("C62", 270, 208, V("1"));
}

/// The computer and the card.
#[rustfmt::skip]
fn main_computer(s: &mut Sheet) {
    // computer
    s.head(10, 142, "Computer, data only");
    let rows = ["VBUS=A4+B4", "", "", "CC1=A5", "", "CC2=B5", "", "", "", "", "D+=A6+B6", "", "D-=A7+B7", "", "GND=A1+B1+S1+S2+S3+S4", "", "A8", "B8"];
    s.plug("J4", cell(20, 148), &Strip { rows: &rows, way: Way::Right, width: 9 });
    s.c("C28", 36, 151, V("1"));
    s.r("R33", 44, 149, H("2"));
    s.r("R34", 52, 151, V("2"));
    s.r("R31", 44, 161, V("2"));
    s.r("R32", 34, 163, V("2"));
    s.chip("U5", cell(60, 166), 12, &Chip { l: &["", "IO2, IO3=3+4", "IO1, IO4=1+6"], r: &["5", "", "2"], label: Some(label(0.0, -2.3, Align::Left)), ..d() });
    s.c("C31", 82, 169, V("1"));
    s.spring("X1", 54, 181);
    s.spring("X2", 54, 185);
    // card
    s.head(96, 170, "3,3 V for the card");
    s.c("C34", 100, 179, V("1"));
    s.chip("U9", cell(108, 176), 10, &Chip { l: &["3"], r: &["OUT, TAB=2+4"], b: &["", "", "1"], h: 5, ..d() });
    s.capacitor("C35", cell(130, 179), V("1"), true);
    s.c("C32", 140, 179, V("1"));
    s.c("C33", 148, 179, V("1"));
    s.head(96, 194, "microSD card");
    s.r("R47", 108, 205, H("1"));
    s.r("R48", 108, 209, H("1"));
    for (i, (a, b)) in (0..).zip([("1", "8"), ("2", "7"), ("3", "6"), ("4", "5")]) {
        s.r_pins("RN1", cell(124 + 8 * i, 197), [a, b]);
    }
    let r = ["5", "", "", "2"];
    s.chip("U10", cell(160, 212), 12, &Chip { l: &["6", "3", "4", "1"], r: &r, ..d() });
    let rows = ["4", "2", "5", "3", "7", "8", "1", "GND=6+S1+S2+S3+S4", "9", "10"];
    s.plug("J8", cell(180, 192), &Strip { rows: &rows, way: Way::Left, width: 9 });
}
