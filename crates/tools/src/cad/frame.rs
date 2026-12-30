//! Places in space.

pub type V3 = [f64; 3];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn times(a: V3, k: f64) -> V3 {
    a.map(|v| v * k)
}

pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Joins two of them, x with x, y with y and z with z.
pub fn each([a, b, c]: V3, [x, y, z]: V3, join: impl Fn(f64, f64) -> f64) -> V3 {
    [join(a, x), join(b, y), join(c, z)]
}

/// A box along the axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub low: V3,
    pub high: V3,
}

impl Bounds {
    /// Joined with a box, it gives that box: the start of a join.
    pub const EMPTY: Self = Self {
        low: [f64::INFINITY; 3],
        high: [f64::NEG_INFINITY; 3],
    };

    pub fn of(points: &[V3]) -> Self {
        points
            .iter()
            .fold(Self::EMPTY, |all, p| all.with(Self { low: *p, high: *p }))
    }

    pub fn with(self, other: Self) -> Self {
        Self {
            low: each(self.low, other.low, f64::min),
            high: each(self.high, other.high, f64::max),
        }
    }

    pub fn middle(&self) -> V3 {
        each(self.low, self.high, f64::midpoint)
    }

    pub fn size(&self) -> V3 {
        each(self.high, self.low, |high, low| high - low)
    }

    /// Whether a side lies more than `play` mm elsewhere.
    pub fn differs(&self, other: &Self, play: f64) -> bool {
        let far = |a: V3, b: V3| a.iter().zip(b).any(|(a, b)| (a - b).abs() > play);
        far(self.low, other.low) || far(self.high, other.high)
    }

    /// Whether they share more than a layer of `play`, mm.
    pub fn meets(&self, other: &Self, play: f64) -> bool {
        let starts = self.low.iter().zip(other.high);
        let ends = self.high.iter().zip(other.low);
        starts.into_iter().all(|(low, high)| *low < high - play)
            && ends.into_iter().all(|(high, low)| *high > low + play)
    }
}

/// A place and the directions x, y and z there.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub origin: V3,
    pub x: V3,
    pub y: V3,
    pub z: V3,
}

impl Frame {
    pub fn new(origin: V3, x: V3, z: V3) -> Self {
        Self {
            origin,
            x,
            y: cross(z, x),
            z,
        }
    }

    /// x stays x, the front looks up and leans back towards the driver by so many degrees.
    pub fn leaning(origin: V3, degrees: f64) -> Self {
        let (s, c) = degrees.to_radians().sin_cos();
        Self::new(origin, [1.0, 0.0, 0.0], [0.0, -s, c])
    }

    pub fn point(&self, [x, y, z]: V3) -> V3 {
        let way = add(times(self.x, x), times(self.y, y));
        add(self.origin, add(way, times(self.z, z)))
    }

    /// Turned about its z, to the left.
    pub fn turned(&self, degrees: f64) -> Self {
        let (s, c) = degrees.to_radians().sin_cos();
        Self {
            x: add(times(self.x, c), times(self.y, s)),
            y: add(times(self.y, c), times(self.x, -s)),
            ..*self
        }
    }

    /// Row by row, the origin in the last column.
    pub fn matrix(&self) -> Vec<f64> {
        let rows = self.x.iter().zip(self.y).zip(self.z).zip(self.origin);
        rows.flat_map(|(((x, y), z), origin)| [*x, y, z, origin])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_frame_carries_its_points() {
        let frame = Frame::new([1.0, 2.0, 3.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]).turned(90.0);
        let at = frame.point([2.0, 0.0, 5.0]);
        assert!(
            at.iter()
                .zip([1.0, 4.0, 8.0])
                .all(|(a, b)| (a - b).abs() < 1e-12)
        );
        assert_eq!(frame.matrix().len(), 12);
        assert_eq!(frame.matrix()[11], 3.0);
    }
}
