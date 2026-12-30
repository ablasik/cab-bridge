//! What core 1 knows about the desk, for the screen, the page and the PC.

use crate::buttons::Buttons;
use crate::config::LEVERS;
use crate::lever::{Position, Raw};
use crate::module::{ModuleId, ModuleSet};
use crate::motor::MotorView;
use crate::protocol::Line;
use crate::units::Millivolts;

/// The levers, then the headlight knob.
pub const AXES: usize = LEVERS + 1;
/// Nothing for one that is not there or not calibrated: the game does not get it.
pub type Axes = [Option<Position>; AXES];

/// The app has the same numbers (crates/app/src/controller.rs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeverStatus {
    #[default]
    Off,
    Ok,
    NoSensor,
    NoMagnet,
    NotCalibrated,
    /// The lever does not know its angle yet.
    Searching,
    /// A lever module without its 20 V.
    NoPower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LeverState {
    pub raw: Raw,
    pub status: LeverStatus,
    /// AS5600 gain, mid range is best.
    pub agc: u8,
    /// No power until this drive lever was at neutral.
    pub held: bool,
    /// The curve of the haptics editor that is in use.
    pub curve: Option<CurveUse>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveUse {
    Session,
    Trial,
}

/// The supply of the desk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SupplyState {
    /// Voltage at the USB-C socket.
    pub port: Millivolts,
    /// A charger with 20 V feeds the button lamps and the motors.
    pub lamps: bool,
    /// The converter for the 12 V works.
    pub lamp_volts: bool,
    pub faults: SupplyFaults,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SupplyFaults {
    /// The supply of the lamps is shorted or overloaded.
    pub lamp_short: bool,
    /// The converter for the 5 V does not hold its voltage.
    pub weak_five: bool,
}

/// The chips and sockets of the main board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BoardState {
    /// This Pico sits on the main board of the desk.
    pub desk: bool,
    /// The USB-C controller answers and is set up.
    pub power: bool,
    /// The MCP23017 of this layout answers.
    pub expander: bool,
}

/// 24 clicks per revolution, and whether they are pushed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KnobState {
    pub turn: u8,
    pub pushed: bool,
}

/// In the order of `ModuleId::ALL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MotorViews([MotorView; ModuleId::ALL.len()]);

impl MotorViews {
    pub fn new(view: impl FnMut(ModuleId) -> MotorView) -> Self {
        Self(ModuleId::ALL.map(view))
    }

    pub fn of(&self, module: ModuleId) -> MotorView {
        let views = ModuleId::ALL.iter().zip(&self.0);
        let mut found = views.filter(|(id, _)| **id == module);
        found
            .next()
            .map_or_else(MotorView::default, |(_, view)| *view)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputState {
    pub axes: Axes,
    pub levers: [LeverState; LEVERS],
    pub buttons: Buttons,
    /// Position of the headlight knob.
    pub lights: u8,
    pub menu_knob: KnobState,
    pub light_knob: KnobState,
    pub board: BoardState,
    pub supply: SupplyState,
    /// Bit per lever module found since the start.
    pub modules: ModuleSet,
    /// Bit per lever module in use that does not answer.
    pub lost: ModuleSet,
    /// Every place of a lever module was asked once.
    pub searched: bool,
    pub motors: MotorViews,
    /// Lamp commands after the port limit and lamp test.
    pub lamps: Buttons,
    /// No computer at the socket DATA.
    pub data_socket_empty: bool,
    pub frames: u32,
    pub frame: Line,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            axes: [None; AXES],
            levers: [LeverState::default(); LEVERS],
            buttons: Buttons::empty(),
            lights: 0,
            menu_knob: KnobState::default(),
            light_knob: KnobState::default(),
            board: BoardState::default(),
            supply: SupplyState::default(),
            modules: ModuleSet::empty(),
            lost: ModuleSet::empty(),
            searched: false,
            motors: MotorViews::default(),
            lamps: Buttons::empty(),
            data_socket_empty: false,
            frames: 0,
            frame: Line::default(),
        }
    }
}

/// What the PC knows of the gamepad. A report it is not ready for is left out and not noted, so the next one has it.
#[derive(Debug, Clone, Copy)]
pub struct GamepadReport {
    sent: Option<Gamepad>,
}

/// What a report says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Gamepad {
    pub axes: Axes,
    pub buttons: Buttons,
}

impl Default for GamepadReport {
    fn default() -> Self {
        Self {
            sent: Some(Gamepad::default()),
        }
    }
}

impl GamepadReport {
    /// The PC went away and knows nothing any more: the next report goes out whatever it says.
    pub const fn forget(&mut self) {
        self.sent = None;
    }

    pub fn due(&mut self, new: Gamepad, ready: bool) -> bool {
        let new = Some(new);
        if !ready || self.sent == new {
            return false;
        }
        self.sent = new;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_the_pc_is_not_ready_for_is_not_lost() {
        let mut pad = GamepadReport::default();
        let mut now = Gamepad::default();
        now.axes[0] = Some(Position::MIN);
        assert!(!pad.due(now, false) && pad.due(now, true) && !pad.due(now, true));
        now.buttons = Buttons::HORN_1;
        assert!(!pad.due(now, false) && pad.due(now, true));
        pad.forget();
        assert!(!pad.due(now, false) && pad.due(now, true) && !pad.due(now, true));
    }
}
