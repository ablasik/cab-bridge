//! Force curve of the haptics editor, for one session only. Never stored in the calibration record.

use crate::feels::{Feel, FeelPoint};
use crate::haptic::{GRIP, RAD};
use crate::lever::{Emergency, Ends, Haptics, LeverConfig, LeverKind, MODULE_TURN};
use crate::units::{NewtonMetres, Percent, Radians};

/// Angle in 0.01 degrees from the centre of travel, grip force in 0.01 N.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CurvePoint {
    pub x: i16,
    pub away: i16,
    pub back: i16,
}

#[derive(Debug, Clone, Copy)]
pub struct ForceCurve {
    points: [CurvePoint; Self::LIMIT],
    count: usize,
    settings: CurveSettings,
}

/// The settings that come with the points of a curve.
#[derive(Debug, Clone, Copy)]
pub struct CurveSettings {
    /// The feel it was made from.
    pub base: Feel,
    pub strength: Percent,
    pub damping: Percent,
    /// A trial gives only a quarter of the force, for some seconds.
    pub trial: bool,
}

/// Strict decimal field: no empty one, no overflow, no sign but a minus.
fn number(text: &str) -> Option<i16> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let plain = (1..=4).contains(&digits.len()) && digits.bytes().all(|c| c.is_ascii_digit());
    if plain { text.parse().ok() } else { None }
}

fn point(text: &str) -> Option<CurvePoint> {
    let mut fields = text.split(':').map(number);
    let point = CurvePoint {
        x: fields.next()??,
        away: fields.next()??,
        back: fields.next()??,
    };
    fields.next().is_none().then_some(point)
}

impl ForceCurve {
    pub const LIMIT: usize = 80;

    /// From `x:away:back,x:away:back,...`.
    pub fn parse(text: &str, settings: CurveSettings) -> Option<Self> {
        let mut points = [CurvePoint::default(); Self::LIMIT];
        let mut count = 0;
        for field in text.split(',') {
            *points.get_mut(count)? = point(field)?;
            count += 1;
        }
        let curve = Self {
            points,
            count,
            settings,
        };
        curve.valid().then_some(curve)
    }

    pub const fn settings(&self) -> &CurveSettings {
        &self.settings
    }

    pub fn points(&self) -> &[CurvePoint] {
        self.points.get(..self.count).unwrap_or_default()
    }

    fn valid(&self) -> bool {
        let points = self.points();
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return false;
        };
        if first.x != -4444 || last.x != 4444 || first.away < 0 || last.back > 0 {
            return false;
        }
        // The directional term may dissipate energy only.
        let honest = points
            .iter()
            .all(|p| p.away >= -600 && p.back <= 600 && (0..=300).contains(&(p.back - p.away)));
        // Keep both slopes below the spring loop's flank limit on the restoring side.
        honest
            && points.iter().zip(points.iter().skip(1)).all(|(p, q)| {
                let dx = i32::from(q.x) - i32::from(p.x);
                let gentle = |from: i16, to: i16| {
                    let dy = 10 * (i32::from(to) - i32::from(from));
                    (-24 * dx..=38 * dx).contains(&dy)
                };
                dx > 0 && gentle(p.away, q.away) && gentle(p.back, q.back)
            })
    }

    /// Keeps the factory force through the two points either side of neutral (OFF on the cruise lever, released end on a
    /// brake). Extra knots inside the protected interval must lie on that same straight line.
    pub fn fits(&self, lever: &LeverConfig) -> bool {
        let base = self.settings.base;
        let original = base.table();
        let strong = self.settings.strength.get() >= Haptics::MIN_STRENGTH;
        let same = lever.haptics.feel == Some(base) && lever.fits(Some(base));
        let Some(ends) = lever
            .range()
            .filter(|_| lever.source.is_module() && lever.calibrated())
        else {
            return false;
        };
        let zone = lever.emergency.max(original.emergency);
        let free = zone == Emergency::ZERO && lever.kind == LeverKind::Drive;
        strong
            && same
            && (free || self.keeps_ridge(original.points, zone))
            && self.keeps_neutral(original.points, neutral_angle(lever, ends))
    }

    /// Every original point up to and including the far side of the emergency ridge. A two-end brake reaches its final
    /// notch at -44 degrees.
    fn keeps_ridge(&self, original: &[FeelPoint], zone: Emergency) -> bool {
        let last = -4444 + i32::from(zone.get()).max(145) * 9 + 200;
        let end = original.iter().position(|p| i32::from(p.deg) >= last);
        let ridge = original.iter().take(end.map_or(original.len(), |i| i + 1));
        let mut points = self.points().iter();
        ridge.copied().all(|p| {
            points
                .next()
                .is_some_and(|q| q.x == p.deg && q.away == p.newton && q.back == p.newton)
        })
    }

    fn keeps_neutral(&self, original: &[FeelPoint], angle: i32) -> bool {
        let mut parts = original.iter().zip(original.iter().skip(1));
        let part = parts
            .clone()
            .find(|(_, high)| i32::from(high.deg) >= angle)
            .or_else(|| parts.next_back());
        let Some((low, high)) = part else {
            return false;
        };
        let span = i32::from(high.deg) - i32::from(low.deg);
        let rise = i32::from(high.newton) - i32::from(low.newton);
        let inside = || {
            self.points()
                .iter()
                .filter(|p| (low.deg..=high.deg).contains(&p.x))
        };
        let straight = inside().all(|p| {
            let force = i32::from(p.away) + i32::from(p.back) - 2 * i32::from(low.newton);
            let line = 2 * rise * (i32::from(p.x) - i32::from(low.deg));
            (force * span - line).abs() <= span
        });
        straight && inside().any(|p| p.x == low.deg) && inside().any(|p| p.x == high.deg)
    }

    /// What the curve asks for. Continuous velocity blend through zero, no direction flip at a standstill.
    pub fn torque(&self, angle: Radians, rad_per_second: f32) -> NewtonMetres {
        /// Maximum extra damping at the largest (3 N) gap is 0.066 Nms/rad.
        const BLEND: f32 = 2.4;
        let x = angle.0 / RAD * 100.0;
        let points = self.points();
        let passed = points.partition_point(|p| f32::from(p.x) <= x);
        let left = passed.saturating_sub(1).min(points.len().saturating_sub(2));
        let (Some(a), Some(b)) = (points.get(left), points.get(left + 1)) else {
            return NewtonMetres(0.0);
        };
        let (from, to) = (f32::from(a.x), f32::from(b.x));
        let share = if x <= from {
            0.0
        } else if x >= to {
            1.0
        } else {
            (x - from) / (to - from)
        };
        let between = |a: i16, b: i16| f32::from(a) + f32::from(b - a) * share;
        let away = between(a.away, b.away);
        let back = between(a.back, b.back);
        let mix = (rad_per_second / BLEND).clamp(-1.0, 1.0);
        let strength = if self.settings.trial {
            0.25
        } else {
            self.settings.strength.share()
        };
        NewtonMetres((back + away + (away - back) * mix) * 0.005 * GRIP * strength)
    }
}

/// Where the table has the neutral of this lever, in 0.01 degrees.
fn neutral_angle(lever: &LeverConfig, ends: Ends) -> i32 {
    match (lever.kind, lever.neutral) {
        (LeverKind::Brake, _) => 4444,
        (LeverKind::Drive, Some(neutral)) => {
            let turn = if ends.high > ends.low { 36000 } else { -36000 };
            lever.source.steps(ends.middle(), neutral) * turn / MODULE_TURN
        }
        (LeverKind::Drive, None) => -4444,
    }
}
