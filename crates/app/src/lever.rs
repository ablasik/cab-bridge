//! The travel of a lever, as src-firmware/firmware/lever.h has it.

use crate::controller::Lever;

pub const LOW: u8 = 1;
pub const NEUTRAL: u8 = 2;
pub const HIGH: u8 = 4;
/// This source is a magnet, whose angle wraps at 4096. The encoder of a lever module does not.
const ANGLE: u8 = 4;

fn way(lever: &Lever, to: i32) -> i32 {
    let d = to - lever.low;
    match d {
        _ if lever.source != ANGLE => d,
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

pub fn has_point(lever: &Lever, point: u8) -> bool {
    lever.points & point != 0
}

pub fn is_calibrated(lever: &Lever) -> bool {
    has_point(lever, LOW) && has_point(lever, HIGH)
}

/// The positions of a stepped lever have to rise or fall. None when they do not.
pub fn step_hysteresis(captured: &[i32]) -> Option<i32> {
    let gaps: Vec<i32> = captured.windows(2).map(|w| w[1] - w[0]).collect();
    let one_way = gaps.iter().all(|g| *g > 0) || gaps.iter().all(|g| *g < 0);
    let least = gaps.iter().map(|g| g.abs()).min()?;
    one_way.then_some(least / 3)
}

/// The same way as `travel` in crates/bridge/src/models/axis_mapping.rs.
pub fn travel(neutral: Option<f64>, part: f64, from: f64, to: f64) -> f64 {
    match neutral {
        None => from + part * (to - from),
        Some(notch) if part < 0.5 => from + part * 2.0 * (notch - from),
        Some(notch) => notch + (part - 0.5) * 2.0 * (to - notch),
    }
}

/// Module indices 0..7 start at Source::Module (6). Keep in sync with LeverConfig::centeredDrive.
fn module_drive(l: &Lever) -> bool {
    (6..14).contains(&l.source) && !l.brake
}

pub fn centered_drive(l: &Lever) -> bool {
    module_drive(l) && matches!(l.feel, Some(1 | 6))
}

pub fn manual_drive(l: &Lever) -> bool {
    module_drive(l) && !centered_drive(l) && !l.cruise_from_stop()
}

pub fn needs_manual_neutral(l: &Lever) -> bool {
    manual_drive(l) && !has_point(l, NEUTRAL)
}

/// S4 reserves 0 for OFF, only 8193..16383 is proportional travel.
/// Use encoder travel when possible. This conversion is for the picture only.
pub fn cruise_travel(raw: i32) -> i32 {
    match raw {
        ..0 => -1,
        0..=8192 => 0,
        _ => crate::number::whole(f64::from(raw - 8193) * 16383.0 / f64::from(16383 - 8193)),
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
    fn auto_neutral_belongs_only_to_module_drives_with_the_s1_or_s6_curve() {
        for source in [6, 7, 10, 11] {
            for feel in [1, 6] {
                let drive = lever(source, feel, false, 5);
                assert!(centered_drive(&drive) && !needs_manual_neutral(&drive));
                assert!(!centered_drive(&lever(source, feel, true, 5)));
            }
        }
        for source in [0, 1, 2, 3, 4, 14] {
            assert!(!centered_drive(&lever(source, 1, false, 5)));
        }
        for feel in [0, 5, 7, 8, 9] {
            assert!(!centered_drive(&lever(6, feel, false, 5)));
            assert!(needs_manual_neutral(&lever(6, feel, false, 5)));
            assert!(!needs_manual_neutral(&lever(6, feel, false, 7)));
            assert!(!needs_manual_neutral(&lever(6, feel, true, 5)));
        }
    }

    #[test]
    fn dragon_s4_has_off_at_the_low_end_and_never_needs_a_neutral_point() {
        let cruise = lever(6, 4, false, 5);
        assert!(cruise.cruise_from_stop());
        assert!(!needs_manual_neutral(&cruise) && !centered_drive(&cruise));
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
