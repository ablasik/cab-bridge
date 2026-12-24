use serde::{Deserialize, Serialize};

/// Per-axis calibration from physical lever positions to standard ADC range.
///
/// The three values record the raw ADC reading at each physical position.
/// Normalization uses piecewise linear mapping through center, always producing
/// a monotonically increasing output (lower raw → lower output). Pot direction
/// (inverted flag) is handled separately in the serial reader.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AxisCalibration {
    /// Raw ADC when lever is at physical top.
    pub top: i32,
    /// Raw ADC when lever is at physical bottom.
    pub bottom: i32,
    /// Raw ADC at neutral/center.
    pub center: i32,
    /// Center deadzone as fraction of total range (0.0–0.10).
    #[serde(default = "default_deadzone")]
    pub deadzone: f64,
    /// Sorted ADC values at each detent position (stepped manipulators only).
    #[serde(default)]
    pub step_thresholds: Vec<i32>,
    /// Hysteresis units for step boundary debouncing (auto-computed as min_gap / 3).
    #[serde(default)]
    pub hysteresis: i32,
}

fn default_deadzone() -> f64 {
    0.02
}

impl Default for AxisCalibration {
    fn default() -> Self {
        Self {
            top: 16383,
            bottom: 0,
            center: 8192,
            // The controller has its own neutral zone, a second one would swallow low power.
            deadzone: 0.0,
            step_thresholds: Vec::new(),
            hysteresis: 0,
        }
    }
}

impl AxisCalibration {
    /// 14-bit ADC maximum.
    const ADC_MAX: f64 = 16383.0;

    /// Normalize a raw ADC value to the standard 0–16383 range.
    ///
    /// Uses **piecewise linear** mapping through the calibrated center with
    /// a smooth deadzone:
    ///   [lo .. center-dz]  → [0 .. 8192]
    ///   [center-dz .. center+dz] → 8192  (snap zone)
    ///   [center+dz .. hi]  → [8192 .. 16383]
    ///
    /// The deadzone edges map smoothly to 8192 — no discontinuity.
    /// Output is always monotonically increasing with raw input.
    /// Normalize a raw ADC value for a stepped manipulator.
    ///
    /// Uses captured step thresholds with midpoint boundaries and hysteresis
    /// to snap to the nearest detent. Returns `(normalized_0_16383, step_index)`.
    ///
    /// - Boundaries sit at midpoints between consecutive thresholds.
    /// - Hysteresis: must move past boundary ± hysteresis to change step.
    /// - Rate limit: max 1 step change per call (physically impossible to
    ///   jump 2+ detents in 8ms).
    /// - Supports both ascending and descending ADC-vs-step ordering.
    pub fn normalize_stepped(&self, raw: i32, last_step: Option<usize>) -> (i32, usize) {
        let n = self.step_thresholds.len();
        if n == 0 {
            return (self.normalize(raw), 0);
        }
        if n == 1 {
            return (0, 0);
        }

        let ascending = self.step_thresholds[0] <= self.step_thresholds[n - 1];

        // Midpoint boundaries between consecutive thresholds.
        let boundaries: Vec<i32> = (0..n - 1)
            .map(|i| (self.step_thresholds[i] + self.step_thresholds[i + 1]) / 2)
            .collect();

        // Find step bucket based on pot direction.
        let mut step = 0usize;
        for &b in &boundaries {
            if (ascending && raw > b) || (!ascending && raw < b) {
                step += 1;
            }
        }
        step = step.min(n - 1);

        // Hysteresis + rate limiting when we have history.
        if let Some(last) = last_step {
            if last < n && step != last && self.hysteresis > 0 {
                if step > last {
                    // Moving up: need raw past boundary + hysteresis
                    let bi = last.min(boundaries.len() - 1);
                    let thresh = if ascending {
                        boundaries[bi] + self.hysteresis
                    } else {
                        boundaries[bi] - self.hysteresis
                    };
                    if (ascending && raw <= thresh) || (!ascending && raw >= thresh) {
                        step = last;
                    }
                } else {
                    // Moving down: need raw past boundary - hysteresis
                    let bi = step.min(boundaries.len() - 1);
                    let thresh = if ascending {
                        boundaries[bi] - self.hysteresis
                    } else {
                        boundaries[bi] + self.hysteresis
                    };
                    if (ascending && raw >= thresh) || (!ascending && raw <= thresh) {
                        step = last;
                    }
                }
            }

            // Rate limit: max 1 step per frame.
            if last < n {
                if step > last + 1 {
                    step = last + 1;
                } else if step + 1 < last {
                    step = last - 1;
                }
            }
        }

        // Evenly-spaced output: step → [0..16383].
        let normalized = ((step as f64) * 16383.0 / (n as f64 - 1.0)).round() as i32;
        (normalized.clamp(0, 16383), step)
    }

    pub fn normalize(&self, raw: i32) -> i32 {
        let lo = self.top.min(self.bottom);
        let hi = self.top.max(self.bottom);
        let range = hi - lo;
        if range == 0 {
            return 8192;
        }

        let dz = (range as f64 * self.deadzone.clamp(0.0, 0.10)).round() as i32;
        let center_lo = self.center - dz;
        let center_hi = self.center + dz;

        let clamped = raw.clamp(lo, hi);

        if clamped >= center_lo && clamped <= center_hi {
            // Within deadzone — snap to center
            8192
        } else if clamped < center_lo {
            // Map [lo..center_lo] → [0..8192]
            let seg = center_lo - lo;
            if seg <= 0 {
                return 0;
            }
            let t = (clamped - lo) as f64 / seg as f64;
            (t * 8192.0).round().clamp(0.0, Self::ADC_MAX) as i32
        } else {
            // Map [center_hi..hi] → [8192..16383]
            let seg = hi - center_hi;
            if seg <= 0 {
                return 16383;
            }
            let t = (clamped - center_hi) as f64 / seg as f64;
            (8192.0 + t * 8191.0).round().clamp(0.0, Self::ADC_MAX) as i32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_identity_mapping() {
        let cal = AxisCalibration::default();
        assert_eq!(cal.normalize(0), 0);
        assert_eq!(cal.normalize(16383), 16383);
    }

    #[test]
    fn default_changes_nothing() {
        let cal = AxisCalibration::default();
        for raw in [0, 1, 8100, 8191, 8192, 8193, 8300, 16382, 16383] {
            assert_eq!(cal.normalize(raw), raw);
        }
    }

    #[test]
    fn asymmetric_pot_center_maps_to_8192() {
        let cal = AxisCalibration {
            top: 15800,
            bottom: 400,
            center: 8500,
            deadzone: 0.02,
            ..Default::default()
        };
        assert_eq!(cal.normalize(8500), 8192);
    }

    #[test]
    fn center_deadzone_smooth_transition() {
        let cal = AxisCalibration {
            top: 16000,
            bottom: 0,
            center: 8000,
            deadzone: 0.02,
            ..Default::default()
        };
        // Deadzone = 16000 * 0.02 = 320 units → [7680, 8320]

        // At deadzone edge: should be 8192
        assert_eq!(cal.normalize(7680), 8192);
        assert_eq!(cal.normalize(8320), 8192);

        // Just outside lower edge: should be 8191 (smooth, not a jump)
        let val = cal.normalize(7679);
        assert!((8190..=8192).contains(&val), "expected ~8191, got {val}");

        // Just outside upper edge: should be 8193 (smooth)
        let val = cal.normalize(8321);
        assert!((8192..=8194).contains(&val), "expected ~8193, got {val}");
    }

    #[test]
    fn full_range_endpoints() {
        let cal = AxisCalibration {
            top: 15800,
            bottom: 400,
            center: 8100,
            deadzone: 0.02,
            ..Default::default()
        };
        assert_eq!(cal.normalize(400), 0);
        assert_eq!(cal.normalize(15800), 16383);
    }

    #[test]
    fn beyond_range_clamps() {
        let cal = AxisCalibration {
            top: 15800,
            bottom: 400,
            center: 8100,
            deadzone: 0.02,
            ..Default::default()
        };
        assert_eq!(cal.normalize(0), 0);
        assert_eq!(cal.normalize(16383), 16383);
    }

    #[test]
    fn inverted_pot_monotonic_output() {
        let cal = AxisCalibration {
            top: 400,
            bottom: 15800,
            center: 8200,
            deadzone: 0.02,
            ..Default::default()
        };
        assert_eq!(cal.normalize(400), 0);
        assert_eq!(cal.normalize(8200), 8192);
        assert_eq!(cal.normalize(15800), 16383);
    }

    #[test]
    fn zero_range_returns_center() {
        let cal = AxisCalibration {
            top: 5000,
            bottom: 5000,
            center: 5000,
            deadzone: 0.02,
            ..Default::default()
        };
        assert_eq!(cal.normalize(5000), 8192);
    }

    #[test]
    fn large_deadzone_still_works() {
        let cal = AxisCalibration {
            top: 16000,
            bottom: 0,
            center: 8000,
            deadzone: 0.10,
            ..Default::default()
        };
        // Deadzone = 1600 → [6400, 9600]
        assert_eq!(cal.normalize(6400), 8192);
        assert_eq!(cal.normalize(9600), 8192);
        assert_eq!(cal.normalize(0), 0);
        assert_eq!(cal.normalize(16000), 16383);
    }

    #[test]
    fn zero_deadzone_no_snap() {
        let cal = AxisCalibration {
            top: 16000,
            bottom: 0,
            center: 8000,
            deadzone: 0.0,
            ..Default::default()
        };
        assert_eq!(cal.normalize(8000), 8192);
        // One unit away should NOT snap
        let val = cal.normalize(8001);
        assert!(val > 8192, "expected > 8192 with no deadzone, got {val}");
    }

    // ── normalize_stepped tests ─────────────────────────────────────

    fn stepped_cal(thresholds: Vec<i32>, hysteresis: i32) -> AxisCalibration {
        AxisCalibration {
            step_thresholds: thresholds,
            hysteresis,
            ..Default::default()
        }
    }

    #[test]
    fn stepped_evenly_spaced_three_steps() {
        let cal = stepped_cal(vec![0, 8192, 16383], 0);
        assert_eq!(cal.normalize_stepped(0, None), (0, 0));
        assert_eq!(cal.normalize_stepped(8192, None), (8192, 1));
        assert_eq!(cal.normalize_stepped(16383, None), (16383, 2));
        // Midpoint boundary at 4096 — raw 4097 should be step 1
        assert_eq!(cal.normalize_stepped(4097, None).1, 1);
        // raw 4096 should be step 0 (not > boundary)
        assert_eq!(cal.normalize_stepped(4096, None).1, 0);
    }

    #[test]
    fn stepped_nine_brake_positions() {
        // Simulated 9-step brake with non-uniform spacing
        let cal = stepped_cal(
            vec![1240, 3102, 5480, 7841, 9200, 10600, 12000, 13500, 15200],
            0,
        );
        // At each threshold, should snap to that step
        assert_eq!(cal.normalize_stepped(1240, None).1, 0);
        assert_eq!(cal.normalize_stepped(3102, None).1, 1);
        assert_eq!(cal.normalize_stepped(15200, None).1, 8);
        // Output range should span 0..16383
        let (out, _) = cal.normalize_stepped(1240, None);
        assert_eq!(out, 0);
        let (out, _) = cal.normalize_stepped(15200, None);
        assert_eq!(out, 16383);
    }

    #[test]
    fn stepped_hysteresis_prevents_oscillation() {
        // 3 steps: 1000, 5000, 9000. Boundaries at 3000, 7000.
        let cal = stepped_cal(vec![1000, 5000, 9000], 200);
        // Start at step 0
        let (_, s) = cal.normalize_stepped(2900, Some(0));
        assert_eq!(
            s, 0,
            "should stay at 0 — within hysteresis of boundary 3000"
        );
        let (_, s) = cal.normalize_stepped(3100, Some(0));
        assert_eq!(
            s, 0,
            "should stay at 0 — raw 3100 < boundary 3000 + hyst 200"
        );
        let (_, s) = cal.normalize_stepped(3201, Some(0));
        assert_eq!(
            s, 1,
            "should move to 1 — raw 3201 > boundary 3000 + hyst 200"
        );

        // Coming down from step 1
        let (_, s) = cal.normalize_stepped(3000, Some(1));
        assert_eq!(
            s, 1,
            "should stay at 1 — raw 3000 >= boundary 3000 - hyst 200"
        );
        let (_, s) = cal.normalize_stepped(2799, Some(1));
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
        let (_, s) = cal.normalize_stepped(12500, Some(0));
        assert_eq!(s, 1, "rate limited: 0→4 becomes 0→1");
        // From step 5, raw at step 1 position
        let (_, s) = cal.normalize_stepped(2000, Some(5));
        assert_eq!(s, 4, "rate limited: 5→1 becomes 5→4");
    }

    #[test]
    fn stepped_empty_thresholds_falls_back() {
        let cal = AxisCalibration::default();
        let (val, step) = cal.normalize_stepped(8192, None);
        assert_eq!(step, 0);
        assert_eq!(val, cal.normalize(8192));
    }

    #[test]
    fn stepped_descending_thresholds() {
        // Pot wired in reverse: step 0 at high ADC, step 2 at low ADC
        let cal = stepped_cal(vec![15000, 8000, 1000], 0);
        // At step 0 threshold (15000)
        assert_eq!(cal.normalize_stepped(15000, None).1, 0);
        // At step 2 threshold (1000)
        assert_eq!(cal.normalize_stepped(1000, None).1, 2);
        // Boundary between step 0 and 1 at (15000+8000)/2 = 11500
        // For descending, raw < 11500 → step 1
        assert_eq!(cal.normalize_stepped(11499, None).1, 1);
        assert_eq!(cal.normalize_stepped(11500, None).1, 0);
    }

    #[test]
    fn stepped_single_threshold() {
        let cal = stepped_cal(vec![8000], 0);
        assert_eq!(cal.normalize_stepped(5000, None), (0, 0));
    }
}
