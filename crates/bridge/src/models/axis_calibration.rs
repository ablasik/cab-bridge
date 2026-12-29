use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

/// The stored stops of a stepped lever, for one whose stops are not evenly spaced. Everything else about a lever is
/// calibrated in the controller.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AxisCalibration {
    /// ADC value at each detent position, rising or falling.
    #[serde(default)]
    pub step_thresholds: Vec<i32>,
    /// Hysteresis units for step boundary debouncing (auto-computed as `min_gap` / 3).
    #[serde(default)]
    pub hysteresis: i32,
}

impl AxisCalibration {
    /// The step a raw value belongs to: the nearest stop.
    ///
    /// - Boundaries sit at midpoints between consecutive thresholds.
    /// - Hysteresis: must move past boundary ± hysteresis to change step.
    /// - Rate limit: max 1 step change per call (physically impossible to
    ///   jump 2+ detents in 8ms).
    /// - Supports both ascending and descending ADC-vs-step ordering.
    pub fn step_at(&self, raw: i32, last_step: Option<usize>) -> usize {
        let stops = &self.step_thresholds;
        let [first, .., end] = stops[..] else {
            return 0;
        };
        // Stops that fall are stops that rise, seen in a mirror.
        let mirror = if first <= end { 1 } else { -1 };
        let raw = raw * mirror;
        let boundaries: Vec<i32> = stops
            .iter()
            .zip(stops.iter().skip(1))
            .map(|(low, high)| i32::midpoint(*low, *high) * mirror)
            .collect();
        let step = boundaries.iter().filter(|b| raw > **b).count();

        let Some(last) = last_step.filter(|last| *last < stops.len()) else {
            return step;
        };
        let near = self.hysteresis;
        let stays = near > 0
            && match step.cmp(&last) {
                Ordering::Greater => boundaries.get(last).is_some_and(|b| raw <= b + near),
                Ordering::Less => {
                    let below = last.checked_sub(1).and_then(|i| boundaries.get(i));
                    below.is_some_and(|b| raw >= b - near)
                }
                Ordering::Equal => true,
            };
        if stays {
            return last;
        }
        step.clamp(last.saturating_sub(1), last + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stepped_cal(thresholds: Vec<i32>, hysteresis: i32) -> AxisCalibration {
        AxisCalibration {
            step_thresholds: thresholds,
            hysteresis,
        }
    }

    #[test]
    fn a_large_jump_uses_the_boundary_next_to_the_previous_step() {
        for descending in [false, true] {
            let raw = |x| if descending { 16000 - x } else { x };
            let cal = stepped_cal([0, 4000, 8000, 12000, 16000].map(raw).to_vec(), 1333);
            let mut last = 4;
            for (sample, expected) in [
                (5500, 3),
                (5500, 2),
                (5500, 2),
                (4667, 2),
                (4666, 1),
                (15000, 2),
                (15000, 3),
                (15334, 4),
            ] {
                last = cal.step_at(raw(sample), Some(last));
                assert_eq!(last, expected);
            }
        }
    }

    #[test]
    fn stepped_evenly_spaced_three_steps() {
        let cal = stepped_cal(vec![0, 8192, 16383], 0);
        assert_eq!(cal.step_at(0, None), 0);
        assert_eq!(cal.step_at(8192, None), 1);
        assert_eq!(cal.step_at(16383, None), 2);
        // Midpoint boundary at 4096 — raw 4097 should be step 1
        assert_eq!(cal.step_at(4097, None), 1);
        // raw 4096 should be step 0 (not > boundary)
        assert_eq!(cal.step_at(4096, None), 0);
    }

    #[test]
    fn stepped_nine_brake_positions() {
        // Simulated 9-step brake with non-uniform spacing
        let cal = stepped_cal(
            vec![1240, 3102, 5480, 7841, 9200, 10600, 12000, 13500, 15200],
            0,
        );
        // At each threshold, should snap to that step
        assert_eq!(cal.step_at(1240, None), 0);
        assert_eq!(cal.step_at(3102, None), 1);
        assert_eq!(cal.step_at(15200, None), 8);
    }

    #[test]
    fn stepped_hysteresis_prevents_oscillation() {
        // 3 steps: 1000, 5000, 9000. Boundaries at 3000, 7000.
        let cal = stepped_cal(vec![1000, 5000, 9000], 200);
        // Start at step 0
        let s = cal.step_at(2900, Some(0));
        assert_eq!(
            s, 0,
            "should stay at 0 — within hysteresis of boundary 3000"
        );
        let s = cal.step_at(3100, Some(0));
        assert_eq!(
            s, 0,
            "should stay at 0 — raw 3100 < boundary 3000 + hyst 200"
        );
        let s = cal.step_at(3201, Some(0));
        assert_eq!(
            s, 1,
            "should move to 1 — raw 3201 > boundary 3000 + hyst 200"
        );

        // Coming down from step 1
        let s = cal.step_at(3000, Some(1));
        assert_eq!(
            s, 1,
            "should stay at 1 — raw 3000 >= boundary 3000 - hyst 200"
        );
        let s = cal.step_at(2799, Some(1));
        assert_eq!(
            s, 0,
            "should drop to 0 — raw 2799 < boundary 3000 - hyst 200"
        );
    }

    #[test]
    fn stepped_rate_limiter() {
        // 6 steps, no hysteresis — test that we can't jump more than 1 step
        let cal = stepped_cal(vec![0, 3000, 6000, 9000, 12000, 16383], 0);
        // From step 0, raw at step 4 position
        let s = cal.step_at(12500, Some(0));
        assert_eq!(s, 1, "rate limited: 0→4 becomes 0→1");
        // From step 5, raw at step 1 position
        let s = cal.step_at(2000, Some(5));
        assert_eq!(s, 4, "rate limited: 5→1 becomes 5→4");
    }

    #[test]
    fn stepped_descending_thresholds() {
        // Pot wired in reverse: step 0 at high ADC, step 2 at low ADC
        let cal = stepped_cal(vec![15000, 8000, 1000], 0);
        // At step 0 threshold (15000)
        assert_eq!(cal.step_at(15000, None), 0);
        // At step 2 threshold (1000)
        assert_eq!(cal.step_at(1000, None), 2);
        // Boundary between step 0 and 1 at (15000+8000)/2 = 11500
        // For descending, raw < 11500 → step 1
        assert_eq!(cal.step_at(11499, None), 1);
        assert_eq!(cal.step_at(11500, None), 0);
    }

    #[test]
    fn stepped_single_threshold() {
        let cal = stepped_cal(vec![8000], 0);
        assert_eq!(cal.step_at(5000, None), 0);
    }
}
