//! What core 1 knows about the desk, for the screen, the page and the PC.

use crate::buttons::Buttons;
use crate::config::LEVERS;
use crate::lever::{LeverConfig, Position, Raw};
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

impl LeverStatus {
    /// The sensor tells where the lever is.
    pub const fn works(self) -> bool {
        matches!(self, Self::Ok | Self::NotCalibrated)
    }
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
    /// The zero where each lever was since the start, so that it may give power. Other settings of the lever move it.
    free: [Option<Position>; LEVERS],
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
            free: [None; LEVERS],
        }
    }
}

impl GamepadReport {
    /// The PC went away and knows nothing any more: the next report goes out whatever it says, but without power.
    pub const fn forget(&mut self) {
        self.sent = None;
        self.free = [None; LEVERS];
    }

    /// No app holds the power back here, so a drive lever stays at its zero until it was there. So does one without a
    /// position: the middle of the gamepad would be half the power.
    pub fn hold(&mut self, mut axes: Axes, levers: &[Option<LeverConfig>; LEVERS]) -> Axes {
        for ((axis, free), lever) in axes.iter_mut().zip(&mut self.free).zip(levers) {
            let zero = lever.as_ref().and_then(LeverConfig::zero);
            *free = zero.filter(|zero| axis.is_some_and(|at| *free == Some(*zero) || at <= *zero));
            if free.is_none() {
                *axis = zero.or(*axis);
            }
        }
        axes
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
    use crate::lever::{LeverKind, Source};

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

    #[test]
    fn a_lever_gives_the_gamepad_no_power_before_it_was_at_zero() {
        let lever = |kind, neutral: Option<u16>| LeverConfig {
            low: Some(Raw(2500)),
            neutral: neutral.map(Raw),
            high: Some(Raw(1590)),
            ..LeverConfig::new(Source::Angle, kind)
        };
        let drive = lever(LeverKind::Drive, Some(2045));
        let straight = lever(LeverKind::Drive, None);
        let brake = lever(LeverKind::Brake, None);
        let (min, zero, max) = (Position::MIN, Position::NEUTRAL, Position::MAX);
        let mut pad = GamepadReport::default();
        let mut given = |positions: [Option<Position>; 3]| {
            let mut axes: Axes = [None; AXES];
            let mut levers = [None; LEVERS];
            axes[..3].copy_from_slice(&positions);
            levers[..3].copy_from_slice(&[Some(drive), Some(straight), Some(brake)]);
            let held = pad.hold(axes, &levers);
            [held[0], held[1], held[2]]
        };
        // The start, also before the first reading.
        let at_rest = [Some(zero), Some(min), Some(max)];
        assert_eq!(given([None, None, Some(max)]), at_rest);
        assert_eq!(given([Some(max); 3]), at_rest);
        // The middle is half the power of a lever without a neutral point.
        assert_eq!(given([Some(zero); 3]), [Some(zero), Some(min), Some(zero)]);
        assert_eq!(
            given([Some(max), Some(min), None]),
            [Some(max), Some(min), None]
        );
        assert_eq!(given([Some(max); 3]), [Some(max); 3]);
        // A lever that loses its position starts again.
        assert_eq!(given([None, None, Some(max)]), at_rest);
        assert_eq!(given([Some(max); 3]), at_rest);
        // The brake half of a combined lever works at once.
        assert_eq!(given([Some(min); 3]), [Some(min); 3]);
        assert_eq!(given([Some(max); 3]), [Some(max); 3]);
        // For a PC that was away every lever starts again, and so does one with other settings.
        let first = |pad: &mut GamepadReport, lever: LeverConfig, at| {
            let mut axes: Axes = [None; AXES];
            axes[0] = Some(at);
            let mut levers = [None; LEVERS];
            levers[0] = Some(lever);
            pad.hold(axes, &levers)[0]
        };
        pad.forget();
        assert_eq!(first(&mut pad, drive, max), Some(zero));
        assert_eq!(first(&mut pad, drive, zero), Some(zero));
        assert_eq!(first(&mut pad, straight, zero), Some(min));
        assert_eq!(first(&mut pad, straight, min), Some(min));
        assert_eq!(first(&mut pad, straight, zero), Some(zero));
        let reset = LeverConfig {
            high: None,
            ..straight
        };
        assert_eq!(first(&mut pad, reset, zero), Some(zero));
        assert_eq!(first(&mut pad, straight, zero), Some(min));
    }
}
