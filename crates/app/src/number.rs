//! Conversions between kinds of numbers that can lose something. Each says what happens to a value that does not fit.

/// The nearest whole number. Beyond the range it is the end of the range, and NaN is 0.
#[expect(clippy::cast_possible_truncation, reason = "as described")]
pub fn whole(v: f64) -> i32 {
    v.round() as i32
}

/// A place in a list: without the fraction, and 0 for everything below 0 and for NaN.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "as described"
)]
pub fn index(v: f64) -> usize {
    v as usize
}

/// For drawing, where fewer digits are needed.
#[expect(clippy::cast_possible_truncation, reason = "as described")]
pub fn narrow(v: f64) -> f32 {
    v as f32
}

/// An angle as it is shown, without a minus before a zero.
pub fn degrees(v: f64) -> String {
    let tenths = (v * 10.0).round() + 0.0;
    format!("{}°", crate::readout::fixed(tenths / 10.0, 1))
}

/// Number of a lever, button or lamp. One that does not fit is 255, which the desk refuses.
pub fn byte(v: usize) -> u8 {
    u8::try_from(v).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_that_do_not_fit_stay_at_the_end() {
        assert_eq!(
            (whole(-2.5), whole(1e12), whole(f64::NAN)),
            (-3, i32::MAX, 0)
        );
        assert_eq!((index(2.9), index(-1.0), index(f64::NAN)), (2, 0, 0));
        assert_eq!(degrees(-0.04), "0.0°");
        assert_eq!(degrees(-1.26), "-1.3°");
        assert_eq!((byte(255), byte(256)), (255, 255));
    }
}
