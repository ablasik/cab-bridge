//! The way of a cable: straight pieces joined by arcs, and soft curves at its ends.

use super::frame::{V3, add, cross, times};

pub fn minus(a: V3, b: V3) -> V3 {
    add(a, times(b, -1.0))
}

pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn long(a: V3) -> f64 {
    dot(a, a).sqrt()
}

pub fn unit(a: V3) -> V3 {
    times(a, 1.0 / long(a))
}

#[derive(Debug, Clone, Copy)]
pub enum Piece {
    Line(V3, V3),
    /// From `middle` along `x`, then towards `y`: two directions at a right angle, both as long as the radius.
    Arc {
        middle: V3,
        x: V3,
        y: V3,
        angle: f64,
    },
    /// A cubic curve by its four control points.
    Curve([V3; 4]),
}

impl Piece {
    /// `t` from 0 to 1.
    pub fn at(&self, t: f64) -> V3 {
        match self {
            Self::Line(a, b) => add(*a, times(minus(*b, *a), t)),
            Self::Arc {
                middle,
                x,
                y,
                angle,
            } => {
                let (s, c) = (angle * t).sin_cos();
                add(*middle, add(times(*x, c), times(*y, s)))
            }
            Self::Curve([a, b, c, d]) => {
                let u = 1.0 - t;
                let ends = add(times(*a, u * u * u), times(*d, t * t * t));
                let inner = add(times(*b, 3.0 * u * u * t), times(*c, 3.0 * u * t * t));
                add(ends, inner)
            }
        }
    }

    pub fn length(&self) -> f64 {
        match self {
            Self::Line(a, b) => long(minus(*b, *a)),
            Self::Arc { x, angle, .. } => long(*x) * angle,
            Self::Curve(_) => {
                let at = |i: i32| self.at(f64::from(i) / 200.0);
                (0..200).map(|i| long(minus(at(i + 1), at(i)))).sum()
            }
        }
    }

    /// Radius of the tightest bend, mm.
    fn tightest(&self) -> f64 {
        let [a, b, c, d] = match self {
            Self::Line(..) => return f64::INFINITY,
            Self::Arc { x, .. } => return long(*x),
            Self::Curve(points) => points,
        };
        let (p, q, r) = (minus(*b, *a), minus(*c, *b), minus(*d, *c));
        let radius = |i: i32| {
            let t = f64::from(i) / 100.0;
            let u = 1.0 - t;
            let ends = add(times(p, u * u), times(r, t * t));
            let speed = times(add(ends, times(q, 2.0 * u * t)), 3.0);
            let turn = times(add(times(minus(q, p), u), times(minus(r, q), t)), 6.0);
            long(speed).powi(3) / long(cross(speed, turn)).max(1e-12)
        };
        (0..=100).map(radius).fold(f64::INFINITY, f64::min)
    }

    /// The part between two shares of its length. A curve is never cut.
    fn between(&self, from: f64, to: f64) -> Self {
        match self {
            Self::Line(..) => Self::Line(self.at(from), self.at(to)),
            Self::Arc {
                middle,
                x,
                y,
                angle,
            } => {
                let (s, c) = (angle * from).sin_cos();
                Self::Arc {
                    middle: *middle,
                    x: add(times(*x, c), times(*y, s)),
                    y: add(times(*y, c), times(*x, -s)),
                    angle: angle * (to - from),
                }
            }
            Self::Curve(_) => *self,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Way(pub Vec<Piece>);

/// Where a way sets out and where it arrives.
pub struct Directions {
    pub start: V3,
    pub end: V3,
}

/// Where a way turns.
struct Corner {
    radius: f64,
    /// How much of the pieces beside it an arc of radius 1 takes.
    share: f64,
}

impl Corner {
    fn new([before, here, after]: &[V3; 3], radius: f64) -> Self {
        let (u, w) = (minus(*before, *here), minus(*after, *here));
        let half = dot(unit(u), unit(w)).clamp(-1.0, 1.0).acos() / 2.0;
        Self {
            radius,
            share: 1.0 / half.tan(),
        }
    }

    /// The arc gets smaller when it takes more than there is.
    fn fit(&mut self, room: f64) {
        self.radius = self.radius.min(room / self.share);
    }
}

impl Way {
    /// Through all points, with one radius for each inner corner. Two arcs that do not fit between their corners get smaller.
    pub fn new(points: &[V3], radii: &[f64]) -> Self {
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return Self(vec![]);
        };
        let corners = points.array_windows::<3>().zip(radii);
        let mut corners: Vec<Corner> = corners
            .map(|(at, radius)| Corner::new(at, *radius))
            .collect();
        // An arc must not begin before the first point or end behind the last one.
        if let (Some(corner), [from, to, ..]) = (corners.first_mut(), points) {
            corner.fit(long(minus(*to, *from)));
        }
        if let (Some(corner), [.., from, to]) = (corners.last_mut(), points) {
            corner.fit(long(minus(*to, *from)));
        }
        for (i, [here, next]) in points.array_windows().enumerate().skip(1) {
            let Some([one, two]) = corners.get_mut(i - 1..=i) else {
                continue;
            };
            let room = long(minus(*next, *here));
            let taken = one.radius * one.share + two.radius * two.share;
            if taken > room {
                one.radius *= room / taken;
                two.radius *= room / taken;
            }
        }
        let mut pieces = vec![];
        let mut from = *first;
        for ([before, here, after], Corner { radius, .. }) in points.array_windows().zip(corners) {
            let (before, here, after) = (*before, *here, *after);
            let (u, w) = (unit(minus(before, here)), unit(minus(after, here)));
            let half = dot(u, w).clamp(-1.0, 1.0).acos() / 2.0;
            let cut = radius / half.tan();
            let (start, end) = (add(here, times(u, cut)), add(here, times(w, cut)));
            let middle = add(here, times(unit(add(u, w)), radius / half.sin()));
            if long(minus(start, from)) > 1e-6 {
                pieces.push(Piece::Line(from, start));
            }
            pieces.push(Piece::Arc {
                middle,
                x: minus(start, middle),
                y: times(u, -radius),
                angle: std::f64::consts::PI - 2.0 * half,
            });
            from = end;
        }
        pieces.push(Piece::Line(from, *last));
        Self(pieces)
    }

    pub fn length(&self) -> f64 {
        self.0.iter().map(Piece::length).sum()
    }

    /// Radius of its tightest bend, mm.
    pub fn tightest(&self) -> f64 {
        self.0
            .iter()
            .map(Piece::tightest)
            .fold(f64::INFINITY, f64::min)
    }

    /// The place so many mm after the start.
    pub fn at(&self, mut distance: f64) -> V3 {
        for (i, piece) in self.0.iter().enumerate() {
            let length = piece.length();
            if distance <= length || i + 1 == self.0.len() {
                return piece.at((distance / length).min(1.0));
            }
            distance -= length;
        }
        [0.0; 3]
    }

    pub fn directions(&self) -> Directions {
        let step = |piece: &Piece, a: f64, b: f64| unit(minus(piece.at(b), piece.at(a)));
        let nowhere = [0.0; 3];
        Directions {
            start: self.0.first().map_or(nowhere, |p| step(p, 0.0, 1e-6)),
            end: self.0.last().map_or(nowhere, |p| step(p, 1.0 - 1e-6, 1.0)),
        }
    }

    /// Without so many mm at both ends.
    pub fn trimmed(&self, start: f64, end: f64) -> Self {
        let last = self.length() - end;
        let mut done = 0.0;
        let mut out = vec![];
        for piece in &self.0 {
            let length = piece.length();
            let from = ((start - done) / length).clamp(0.0, 1.0);
            let to = ((last - done) / length).clamp(0.0, 1.0);
            if (to - from) * length > 1e-6 {
                out.push(piece.between(from, to));
            }
            done += length;
        }
        Self(out)
    }

    /// A soft curve through three points. The directions at its ends are as long as the curve is stiff there.
    pub fn soft([a, b, c]: [V3; 3], first: V3, last: V3) -> Self {
        let (h, k) = (long(minus(b, a)), long(minus(c, b)));
        // The curvature does not jump in the middle point.
        let slopes = add(
            times(minus(b, a), 3.0 * k / h),
            times(minus(c, b), 3.0 * h / k),
        );
        let sides = add(times(first, k), times(last, h));
        let middle = times(minus(slopes, sides), 1.0 / (2.0 * (h + k)));
        let curve = |from: V3, out: V3, to: V3, into: V3, h: f64| {
            let one = add(from, times(out, h / 3.0));
            Piece::Curve([from, one, minus(to, times(into, h / 3.0)), to])
        };
        Self(vec![
            curve(a, first, b, middle, h),
            curve(b, middle, c, last, k),
        ])
    }
}

/// Two directions at a right angle to a third one and to each other.
#[derive(Debug, PartialEq)]
pub struct Across {
    /// As near to what was wished as it can be.
    pub first: V3,
    pub second: V3,
}

pub fn across(along: V3, wish: V3) -> Across {
    let first = unit(minus(wish, times(along, dot(wish, along))));
    Across {
        first,
        second: cross(along, first),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: V3, b: V3) -> bool {
        long(minus(a, b)) < 1e-4
    }

    #[test]
    fn a_corner_becomes_an_arc() {
        let way = Way::new(&[[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]], &[4.0]);
        let quarter = std::f64::consts::FRAC_PI_2 * 4.0;
        assert!((way.length() - (12.0 + quarter)).abs() < 1e-9);
        assert!(
            near(way.at(6.0), [6.0, 0.0, 0.0]) && near(way.at(6.0 + quarter), [10.0, 4.0, 0.0])
        );
        assert!(
            near(way.directions().start, [1.0, 0.0, 0.0])
                && near(way.directions().end, [0.0, 1.0, 0.0])
        );
        // A radius that does not fit beside the ends gets smaller, and the way never goes back.
        let tight = Way::new(&[[0.0; 3], [2.0, 0.0, 0.0], [2.0, 10.0, 0.0]], &[4.0]);
        assert!((tight.length() - (8.0 + std::f64::consts::PI)).abs() < 1e-9);
        // The cuts lie in the arc and in the last piece.
        let short = way.trimmed(6.0 + quarter / 2.0, 1.0);
        assert!((short.length() - (5.0 + quarter / 2.0)).abs() < 1e-9);
        assert!(
            near(short.at(0.0), way.at(6.0 + quarter / 2.0))
                && near(short.at(99.0), [10.0, 9.0, 0.0])
        );
    }

    #[test]
    fn arcs_that_do_not_fit_get_smaller() {
        let points = [
            [0.0; 3],
            [20.0, 0.0, 0.0],
            [20.0, 10.0, 0.0],
            [40.0, 10.0, 0.0],
        ];
        let way = Way::new(&points, &[8.0, 8.0]);
        // Line, two arcs of 5 without a piece between them, line.
        assert_eq!(way.0.len(), 4);
        assert!((way.length() - (30.0 + 5.0 * std::f64::consts::PI)).abs() < 1e-6);
    }

    #[test]
    fn a_soft_curve_meets_its_points_and_directions() {
        let points = [[0.0; 3], [0.0, 0.0, 2.6], [6.0, 1.0, 9.0]];
        let way = Way::soft(points, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        assert!(near(way.0[0].at(1.0), points[1]) && near(way.0[1].at(1.0), points[2]));
        assert!(
            near(way.directions().start, [0.0, 0.0, 1.0])
                && near(way.directions().end, [1.0, 0.0, 0.0])
        );
        let (Piece::Curve(a), Piece::Curve(b)) = (way.0[0], way.0[1]) else {
            panic!("not two curves");
        };
        assert!(way.tightest() > 0.5 && way.tightest() < 10.0);
        // No kink in the middle.
        assert!(near(unit(minus(a[3], a[2])), unit(minus(b[1], b[0]))));
    }
}
