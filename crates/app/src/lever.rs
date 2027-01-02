//! The travel of a lever, as crates/firmware/src/lever.rs has it.

use cab_bridge::commands::controller::LeverPoint;

use crate::controller::{Lever, Source};
use crate::feels;
use crate::number::whole;
use cab_bridge::models::{AXIS_CENTER, AXIS_MAX};

/// The whole travel of a lever in degrees.
pub const TRAVEL: f32 = 88.6;

/// The steps from the low end to a raw value. The angle of a magnet wraps at 4096.
fn way(lever: &Lever, to: i32) -> i32 {
    let d = to - lever.low;
    match d {
        _ if lever.source != Source::Angle => d,
        2049.. => d - 4096,
        ..-2048 => d + 4096,
        _ => d,
    }
}

/// Place of a raw sensor value on the way from the low end (0) to the high end (1).
pub fn place(lever: &Lever, raw: i32) -> Option<f32> {
    let span = way(lever, lever.high);
    (is_calibrated(lever) && span != 0)
        .then(|| (way(lever, raw) as f32 / span as f32).clamp(0.0, 1.0))
}

pub fn has_point(lever: &Lever, point: LeverPoint) -> bool {
    lever.points & point.bit() != 0
}

pub fn is_calibrated(lever: &Lever) -> bool {
    has_point(lever, LeverPoint::Low) && has_point(lever, LeverPoint::High)
}

/// The positions of a stepped lever have to rise or fall. None when they do not.
pub fn step_hysteresis(captured: &[i32]) -> Option<i32> {
    let pairs = captured.iter().zip(captured.iter().skip(1));
    let gaps: Vec<i32> = pairs.map(|(before, after)| after - before).collect();
    let one_way = gaps.iter().all(|g| *g > 0) || gaps.iter().all(|g| *g < 0);
    let least = gaps.iter().map(|g| g.abs()).min()?;
    one_way.then_some(least / 3)
}

/// The desk finds its neutral from the stops: `LeverConfig::finds_neutral` in crates/firmware/src/lever.rs.
pub fn finds_neutral(l: &Lever) -> bool {
    l.is_module_drive()
        && feels::factory()
            .iter()
            .any(|f| Some(f.id) == l.feel && f.zero.is_some())
}

pub fn manual_drive(l: &Lever) -> bool {
    l.is_module_drive() && !finds_neutral(l) && !l.cruise_from_stop()
}

pub fn needs_manual_neutral(l: &Lever) -> bool {
    manual_drive(l) && !has_point(l, LeverPoint::Neutral)
}

/// S4 reserves the lower half for OFF, only the upper one is proportional travel.
/// Use encoder travel when possible. This conversion is for the picture only.
pub fn cruise_travel(raw: i32) -> i32 {
    const FIRST: i32 = AXIS_CENTER + 1;
    match raw {
        ..0 => -1,
        0..FIRST => 0,
        _ => whole(f64::from(raw - FIRST) * f64::from(AXIS_MAX) / f64::from(AXIS_MAX - FIRST)),
    }
}

#[cfg(test)]
pub fn lever(source: u8, feel: u8, brake: bool, points: u8) -> Lever {
    let json = format!(
        r#"{{"source":{source},"feel":{feel},"brake":{},"points":{points},"low":0,"high":0}}"#,
        u8::from(brake)
    );
    serde_json::from_str(&json).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_neutral_belongs_only_to_module_drives_whose_curve_says_where_it_is() {
        for source in [6, 7, 10, 11] {
            for feel in [1, 6, 11, 12, 13, 14] {
                let drive = lever(source, feel, false, 5);
                assert!(finds_neutral(&drive) && !needs_manual_neutral(&drive));
                assert!(!finds_neutral(&lever(source, feel, true, 5)));
            }
        }
        for source in [0, 1, 2, 3, 4, 14] {
            assert!(!finds_neutral(&lever(source, 1, false, 5)));
        }
        for feel in [0, 5, 7, 8, 9] {
            assert!(!finds_neutral(&lever(6, feel, false, 5)));
            assert!(needs_manual_neutral(&lever(6, feel, false, 5)));
            assert!(!needs_manual_neutral(&lever(6, feel, false, 7)));
            assert!(!needs_manual_neutral(&lever(6, feel, true, 5)));
        }
    }

    #[test]
    fn dragon_s4_has_off_at_the_low_end_and_never_needs_a_neutral_point() {
        let cruise = lever(6, 4, false, 5);
        assert!(cruise.cruise_from_stop());
        assert!(!needs_manual_neutral(&cruise) && !finds_neutral(&cruise));
        assert!(!lever(6, 4, true, 5).cruise_from_stop());
        assert!(!lever(4, 4, false, 5).cruise_from_stop());
    }

    #[test]
    fn s4_serial_readings_do_not_jump_to_half_travel_as_off_is_released() {
        let out = [-1, 0, 8192, 8193, 12288, 16383].map(cruise_travel);
        assert_eq!(out, [-1, 0, 0, 0, 8192, 16383]);
    }

    #[test]
    fn a_magnet_wraps_and_steps_have_to_go_one_way() {
        let mut magnet = lever(4, 0, false, 5);
        (magnet.low, magnet.high) = (4000, 200);
        assert_eq!(place(&magnet, 52), Some(0.5));
        assert_eq!(step_hysteresis(&[100, 400, 700]), Some(100));
        assert_eq!(step_hysteresis(&[100, 400, 300]), None);
        assert_eq!(step_hysteresis(&[100]), None);
    }
}
