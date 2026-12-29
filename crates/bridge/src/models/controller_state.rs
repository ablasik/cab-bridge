use serde::{Deserialize, Serialize};

/// Eight levers and the headlight knob of the desk.
pub const MAX_AXES: usize = 9;
/// Buttons in a frame.
pub const MAX_BUTTONS: usize = 64;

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

/// Raw state received from Pico over serial.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerState {
    /// 14-bit analog values (0–16383) per axis index, -1 for a lever that is not there or not calibrated.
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
    pub fn is_button_pressed(&self, index: u8) -> bool {
        self.buttons.checked_shr(index.into()).unwrap_or(0) & 1 == 1
    }
}

mod hex {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(value: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{value:x}"))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        u64::from_str_radix(&String::deserialize(d)?, 16).map_err(D::Error::custom)
    }
}
