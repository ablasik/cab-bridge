//! What is written to a motor chip before it moves a lever.

use super::{FAR, HEARTBEAT_MS};
use crate::haptic::{
    DAMPER, FORCE_MAX, GRIP, KT, POLES, RATIO, SPRING, Temperature, UNITS_PER_RAD, WEAK, milliamps,
};
use crate::lever::ENCODER_STEPS;
use crate::tmc::{self, BootCommand, Global, Operation, Parameter as P, Subject};
use crate::whole;

pub struct BootRow {
    pub command: BootCommand,
    pub value: u32,
    /// WRITE: these bits of what was read before. READ: bits that have to be `value`.
    pub mask: u32,
}

pub struct Row {
    pub operation: Operation,
    pub subject: Subject,
    pub value: i32,
}

const fn b(command: BootCommand, value: u32) -> BootRow {
    masked(command, value, 0)
}

const fn masked(command: BootCommand, value: u32, mask: u32) -> BootRow {
    BootRow {
        command,
        value,
        mask,
    }
}

const fn sap(parameter: P, value: i32) -> Row {
    Row {
        operation: Operation::SetAxis,
        subject: Subject::parameter(parameter),
        value,
    }
}

const fn sgp(global: Global, value: i32) -> Row {
    Row {
        operation: Operation::SetGlobal,
        subject: Subject::global(global),
        value,
    }
}

/// 1 when the encoder counts against the phases of the motor. Find out on the first motor, see docs/5-electronics.mdx.
const ENCODER_INVERTED: i32 = 0;

/// Gains that make the chip's position loop a spring with SPRING and DAMPER at the lever. A speed of 1 rad/s at the
/// lever is 218741 internal steps for each 1:1 of the belt (PM p. 64), a current of 1 mA is 1024 / 78 raw ones (PM p.
/// 40). The speed loop works in raw current: this is read from PM figures 13 and 15, not written there, so check the
/// stiffness on the first motor.
const SPEED_UNITS: f32 = 218_741.0 * RATIO;
const RAW_PER_MA: f32 = 1024.0 / 78.0;
const POSITION_GAIN: i32 = whole(SPRING / DAMPER * SPEED_UNITS / UNITS_PER_RAD + 0.5);
const VELOCITY_GAIN: i32 =
    whole(DAMPER / (RATIO * KT) * 1000.0 * RAW_PER_MA / SPEED_UNITS * 16_777_216.0 + 0.5);

/// The boot settings, DS p. 88 to 92 and PM p. 12 to 16, and the workaround for erratum EDS-3 (DS p. 104) for the pins
/// that start as something else.
pub const BOOT: [BootRow; 28] = [
    b(BootCommand::SetBank, tmc::BANK_CONFIG),
    b(BootCommand::SetAddress, tmc::CONFIG + 24),
    // clock: crystal of 16 MHz, PLL
    b(
        BootCommand::Write32,
        0x63 | (3 << 9) | (1 << 13) | (1 << 16) | (15 << 18),
    ),
    // PLL_STATUS
    masked(BootCommand::Read32, 1 << 30, 1 << 30),
    b(BootCommand::SetAddress, tmc::CONFIG),
    // VEXT1 5 V for the encoder, a short of it is a fault
    b(BootCommand::Write16, 3 | (1 << 8)),
    b(BootCommand::SetAddress, tmc::CONFIG + 16),
    // outputs: three lamps and the glow
    b(
        BootCommand::Write16,
        (1 << 2) | (1 << 3) | (1 << 4) | (1 << 9),
    ),
    b(BootCommand::SetAddress, tmc::CONFIG + 22),
    // pull-ups of GPIO16 to 18 as they are, GPIO5 is AIN3
    b(BootCommand::Write16, (7 << 9) | (1 << 15)),
    b(BootCommand::SetAddress, tmc::CONFIG + 32),
    // encoder on GPIO17, 13 and 14
    b(
        BootCommand::Write16,
        (1 << 1) | (2 << 10) | (1 << 12) | (1 << 14),
    ),
    b(BootCommand::SetAddress, tmc::CONFIG + 36),
    // brake chopper on GPIO18, watchdog of the chip on
    b(BootCommand::Write16, (1 << 4) | (18 << 5)),
    b(BootCommand::SetAddress, tmc::CONFIG + 6),
    // no SPI, BL_UART_TXEN on GPIO8, 1 Mbit/s from the next frame on
    b(BootCommand::Write16, (1 << 1) | (1 << 5) | (5 << 7)),
    b(BootCommand::SetBank, tmc::BANK_RAM),
    b(BootCommand::SetAddress, 0x4801_3000),
    b(BootCommand::Read32, 0),
    // GPIO2 to 4 are pins, GPIO5 is analog
    masked(BootCommand::Write32, 0x0001_1100, 0x00FF_FF00),
    b(BootCommand::SetAddress, 0x4801_3004),
    b(BootCommand::Read32, 0),
    // GPIO9, 10 and 15
    masked(BootCommand::Write32, 0, 0xF000_0FF0),
    b(BootCommand::SetAddress, 0x4801_3008),
    b(BootCommand::Read32, 0),
    // GPIO16
    masked(BootCommand::Write32, 0, 0x0000_000F),
    b(BootCommand::SetBank, tmc::BANK_CONFIG),
    b(BootCommand::SetAddress, tmc::CONFIG + 8),
];
pub const BAUD_ROW: usize = 15;
pub const CLOCK_ROW: usize = 2;
/// Parameter mode, start.
pub const GO: BootRow = b(BootCommand::Write16, 2 | (1 << 3) | (1 << 12));

pub const SETTINGS: [Row; 34] = [
    sgp(Global::HeartbeatTimeout, HEARTBEAT_MS),
    // for the UART
    sgp(Global::HeartbeatConfig, 1),
    sap(P::CommutationMode, tmc::MODE_OFF),
    sap(P::ExternalTemperatureShutdown, Temperature::CHIP.0 as i32),
    // 125 degrees, PM p. 84
    sap(P::ChipTemperatureShutdown, 24_344),
    // 22.5 V, measured with 3 %: it also lets go above the 21 V of a charger, 0.5 V lower
    sap(P::BrakeChopperVoltageLimit, 225),
    sap(P::BrakeChopperEnable, 1),
    // stepper
    sap(P::MotorType, 2),
    sap(P::MotorPolePairs, POLES),
    sap(P::MotorPwmFrequency, 20_000),
    sap(P::PwmSwitchingScheme, 0),
    // 90 % of the supply
    sap(P::OutputVoltageLimit, 14_745),
    // PM table 27
    sap(P::AdcI1Inverted, 0),
    sap(P::AdcI3Inverted, 0),
    // 50 mOhm, gain 10, peak values, before any current
    sap(P::CurrentScalingFactor, 78),
    sap(P::MaxFlux, milliamps(3.0 * GRIP)),
    // turns the rotor by up to 3.6 degrees, once
    sap(P::OpenloopCurrent, milliamps(3.0 * GRIP)),
    // for 2.3 Ohm and 4.4 mH, settles in 0.2 ms
    sap(P::TorqueP, 352),
    sap(P::TorqueI, 2355),
    sap(P::Abn1Steps, ENCODER_STEPS),
    sap(P::Abn1Direction, ENCODER_INVERTED),
    // pull the rotor to one place and to the next, without the swing of method 0
    sap(P::Abn1InitMethod, 1),
    sap(P::VelocityLoopDownsampling, 0),
    // PM p. 66 for 20 kHz
    sap(P::VelocityMeterSwitchThreshold, 265_306),
    sap(P::VelocityMeterSwitchHysteresis, 26_530),
    sap(P::VelocityNormP, 3),
    sap(P::VelocityP, VELOCITY_GAIN),
    sap(P::VelocityI, 0),
    sap(P::PositionNormP, 0),
    sap(P::PositionP, POSITION_GAIN),
    // 125 mV over a transistor, about 5 A
    sap(P::OcpUvwLowThreshold, 1),
    sap(P::OcpUvwHighThreshold, 1),
    sap(P::OcpY2LowThreshold, 1),
    sap(P::OcpY2HighThreshold, 1),
];

/// Before every start of the motor.
pub const CLEAR: [Row; 4] = [
    sap(P::CommutationMode, tmc::MODE_OFF),
    sap(P::MaxTorque, milliamps(WEAK)),
    sap(P::ErrorFlags, -1),
    sap(P::GdrvErrorFlags, -1),
];

pub const ARM: [Row; 2] = [sap(P::ActualPosition, FAR), sap(P::Abn1ClearOnNextNull, 1)];

pub const STRONG: [Row; 2] = [
    sap(P::Abn1ClearOnNextNull, 0),
    sap(P::MaxTorque, milliamps(FORCE_MAX)),
];
