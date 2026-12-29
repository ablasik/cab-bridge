use serde::{Deserialize, Serialize};

/// Eight levers and the headlight knob of the desk.
pub const MAX_AXES: usize = 9;
/// The headlight knob comes after the levers.
pub const KNOB_AXIS: u8 = 8;
/// The end of an axis in a frame, and its middle. A lever that the desk holds at neutral, because it has no sensor or is
/// not calibrated, stands in the middle too.
pub const AXIS_MAX: i32 = 16383;
pub const AXIS_CENTER: i32 = 8192;
/// Buttons in a frame.
pub const MAX_BUTTONS: usize = 64;

/// Where on its travel an axis stands, from 0 to 1.
pub fn place_on_axis(raw: i32) -> f64 {
    f64::from(raw) / f64::from(AXIS_MAX)
}

/// The value of an axis at a place from 0 to 1.
#[expect(clippy::cast_possible_truncation, reason = "a place from 0 to 1")]
pub fn axis_at(place: f64) -> i32 {
    (place * f64::from(AXIS_MAX)).round() as i32
}

/// Milliseconds since 1970.
pub fn now_ms() -> i64 {
    let since = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

/// The game knows only 32-bit floats: the nearest one.
#[expect(clippy::cast_possible_truncation, reason = "the format of the game")]
pub fn to_game(value: f64) -> f32 {
    value as f32
}

/// Whether two values are the same command. Both come from the same numbers of a profile, so only the exact one counts.
#[expect(clippy::float_cmp, reason = "a value next to it is another command")]
pub fn same_value(a: f64, b: f64) -> bool {
    a == b
}

/// Raw state received from Pico over serial.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerState {
    /// 0 to [`AXIS_MAX`] per axis index, -1 for a lever that is not there or not calibrated.
    pub axes: Vec<i32>,
    /// Button bitmask, bit N = button N pressed. As hexadecimal text in JSON: a number in JavaScript
    /// holds only 53 bits.
    #[serde(with = "hex")]
    pub buttons: u64,
    pub timestamp: i64,
}

impl Default for ControllerState {
    fn default() -> Self {
        Self {
            axes: vec![-1; MAX_AXES],
            buttons: 0,
            timestamp: now_ms(),
        }
    }
}

impl ControllerState {
    /// Where an axis stands. None for a lever that is not there or not calibrated.
    pub fn axis(&self, index: u8) -> Option<i32> {
        self.axes
            .get(usize::from(index))
            .copied()
            .filter(|raw| *raw >= 0)
    }

    pub fn is_button_pressed(&self, index: u8) -> bool {
        self.buttons.checked_shr(index.into()).unwrap_or(0) & 1 == 1
    }
}

mod hex {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde passes a reference"
    )]
    pub fn serialize<S: Serializer>(value: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{value:x}"))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        u64::from_str_radix(&String::deserialize(d)?, 16).map_err(D::Error::custom)
    }
}
