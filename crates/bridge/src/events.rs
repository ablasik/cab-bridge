use crate::models::{ControllerState, SimulatorState};

/// What the bridge tells the window.
#[derive(Clone, Debug)]
pub enum Event {
    Controller(ControllerStatePayload),
    Simulator(SimulatorState),
    /// A line from the desk, for the log on the screen.
    Raw(String),
    Serial(SerialConnectionPayload),
    /// Whether the game is connected.
    Mqtt(bool),
}

#[derive(Clone, Debug)]
pub struct ControllerStatePayload {
    pub state: ControllerState,
    /// Raw ADC values before calibration normalization.
    pub raw_axes: Vec<i32>,
    /// Power stays off after a lost link until the drive lever passes through zero.
    pub drive_held: bool,
}

#[derive(Clone, Debug)]
pub struct SerialConnectionPayload {
    pub connected: bool,
    pub port: Option<String>,
}
