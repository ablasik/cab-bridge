//! What goes over the RS-485 to the motor chip of a lever module.
//! PM = tmc9660-parameter-mode.pdf rev 1, DS = tmc9660.pdf rev 4, both in hardware/platform/datasheets, with the page.

use bitflags::bitflags;
use crc::{Algorithm, Crc, Table};

/// Bootloader and parameter mode have frames of different lengths. Both answer with as many bytes as they got.
pub type BootFrame = [u8; 8];
pub type Frame = [u8; 9];

/// Of the bootloader. The bytes go in with the lowest bit first, and the result is not turned round: the text on DS p. 93
/// says that it is, its examples do not.
const BOOT_CRC: Crc<u8, Table<1>> = Crc::<u8, Table<1>>::new(&Algorithm {
    width: 8,
    poly: 0x07,
    init: 0,
    refin: true,
    refout: false,
    xorout: 0,
    check: 0x04,
    residue: 0,
});

/// Of a chip on the bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Address(u8);

impl Address {
    /// A chip after its reset, DS p. 72.
    pub const NEW: Self = Self(1);
    /// Who asks, DS p. 72.
    pub const HOST: Self = Self(255);
    /// The first and the second module of a side. Odd: the lowest bit is the sync bit of a frame.
    pub const MODULES: [Self; 2] = [Self(3), Self(5)];

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// Commands of the bootloader, DS p. 79 and 80.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BootCommand {
    SetBank = 9,
    SetAddress = 11,
    Read32 = 12,
    Write32 = 18,
    Write16 = 20,
    BootstrapRs485 = 255,
}

/// DS p. 74 and 75.
pub const BANK_RAM: u32 = 0;
pub const BANK_CONFIG: u32 = 5;
/// DS p. 87.
pub const CONFIG: u32 = 0x0002_0000;

/// The last byte of a bootloader frame.
pub fn boot_sum(bytes: &[u8]) -> u8 {
    BOOT_CRC.checksum(bytes)
}

pub fn boot_frame(to: Address, command: BootCommand, value: u32) -> BootFrame {
    let [a, b, c, d] = value.to_be_bytes();
    let head = [0x55, to.0, command as u8];
    let [sync, address, command] = head;
    let sum = boot_sum(&[sync, address, command, a, b, c, d]);
    [sync, address, command, a, b, c, d, sum]
}

/// The value of an answer without an error (status 0, DS p. 80).
pub fn boot_answer(answer: &BootFrame, from: Address) -> Option<u32> {
    let &[host, address, status, a, b, c, d, sum] = answer;
    let right = boot_sum(&[host, address, status, a, b, c, d]) == sum;
    (right && host == Address::HOST.0 && address == from.0 && status == 0)
        .then(|| u32::from_be_bytes([a, b, c, d]))
}

/// Operations of the parameter mode, PM p. 22.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Operation {
    SetAxis = 5,
    GetAxis = 6,
    SetGlobal = 9,
    SetOutput = 14,
    GetInput = 15,
}

/// What an operation is about: a parameter, or the number of a pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subject(u16);

impl Subject {
    pub const fn get(self) -> u16 {
        self.0
    }

    pub const fn parameter(parameter: Parameter) -> Self {
        Self(parameter as u16)
    }

    pub const fn global(global: Global) -> Self {
        Self(global as u16)
    }

    pub const fn pin(number: u8) -> Self {
        Self(number as u16)
    }
}

/// The last byte of any other frame.
pub fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum, byte| sum.wrapping_add(*byte))
}

/// Everything the desk asks for is in bank 0.
pub fn frame(to: Address, operation: Operation, subject: Subject, value: i32) -> Frame {
    let [low, high] = subject.0.to_le_bytes();
    let [a, b, c, d] = value.to_be_bytes();
    let what = operation as u8;
    let place = high << 4;
    let sum = sum(&[to.0, what, low, place, a, b, c, d]);
    [to.0, what, low, place, a, b, c, d, sum]
}

/// What the chip says to a question. PM p. 25.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Done(i32),
    Refused,
}

/// The answer to `operation`, when it is one.
pub fn answer(answer: &Frame, from: Address, operation: Operation) -> Option<Reply> {
    const OK: u8 = 100;
    let &[host, address, status, what, a, b, c, d, check] = answer;
    let right = sum(&[host, address, status, what, a, b, c, d]) == check;
    if !right || host != Address::HOST.0 || address != from.0 || what != operation as u8 {
        return None;
    }
    match status {
        0 => None,
        OK => Some(Reply::Done(i32::from_be_bytes([a, b, c, d]))),
        _ => Some(Reply::Refused),
    }
}

/// Of the motor, PM p. 100 to 144.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Parameter {
    MotorType = 0,
    MotorPolePairs = 1,
    MotorPwmFrequency = 3,
    CommutationMode = 4,
    OutputVoltageLimit = 5,
    MaxTorque = 6,
    MaxFlux = 7,
    PwmSwitchingScheme = 8,
    CurrentScalingFactor = 21,
    AdcI1Inverted = 31,
    AdcI3Inverted = 33,
    OpenloopCurrent = 46,
    Abn1Steps = 90,
    Abn1Direction = 91,
    Abn1InitMethod = 92,
    Abn1InitState = 93,
    Abn1ClearOnNextNull = 99,
    TargetTorque = 104,
    TorqueP = 109,
    TorqueI = 110,
    VelocityP = 127,
    VelocityI = 128,
    VelocityNormP = 129,
    VelocityLoopDownsampling = 135,
    VelocityMeterSwitchThreshold = 137,
    VelocityMeterSwitchHysteresis = 138,
    TargetPosition = 143,
    ActualPosition = 144,
    PositionP = 146,
    PositionNormP = 148,
    BrakeChopperEnable = 212,
    BrakeChopperVoltageLimit = 213,
    OcpUvwLowThreshold = 258,
    OcpUvwHighThreshold = 259,
    OcpY2LowThreshold = 260,
    OcpY2HighThreshold = 261,
    StatusFlags = 289,
    ExternalTemperature = 293,
    ExternalTemperatureShutdown = 294,
    ChipTemperatureShutdown = 297,
    ErrorFlags = 299,
    GdrvErrorFlags = 300,
}

/// Of the chip, PM p. 148.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Global {
    HeartbeatConfig = 3,
    HeartbeatTimeout = 4,
}

/// PM p. 58 and 48.
pub const MODE_OFF: i32 = 0;
pub const MODE_ABN: i32 = 5;
pub const INIT_DONE: i32 = 3;

bitflags! {
    /// PM p. 145.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct StatusFlags: u32 {
        const ADC_CALIBRATED = 0x0000_0800;
        const ABN1_AVAILABLE = 0x2000_0000;
        const _ = !0;
    }

    /// PM p. 146. With each of the named ones the chip has switched the motor off.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ErrorFlags: u32 {
        const WATCHDOG = 0x0000_0200;
        const MOTOR_HOT = 0x0000_2000;
        const CHIP_HOT = 0x0000_4000;
        const DRIVER = 0x0080_0000;
        const HEARTBEAT = 0x0400_0000;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The examples of the manuals: DS p. 93 and 94, PM p. 160.
    #[test]
    fn frames_are_those_of_the_manuals() {
        assert_eq!(BOOT_CRC.checksum(b"123456789"), BOOT_CRC.algorithm.check);
        assert_eq!(boot_sum(&[0x55, 1, 0, 0, 0, 0, 1]), 0x1D);
        let version = [0xFF, 1, 0, 0, 1, 0, 0, 0xA3];
        assert_eq!(boot_answer(&version, Address::NEW), Some(0x0001_0000));
        assert_eq!(boot_answer(&version, Address(3)), None);
        assert_eq!(sum(&[1, 0x94, 0x0A, 2, 0, 0, 0, 0]), 0xA1);
        let minus = frame(
            Address(3),
            Operation::GetAxis,
            Subject::parameter(Parameter::ErrorFlags),
            -2,
        );
        assert_eq!(minus, [3, 6, 0x2B, 0x10, 0xFF, 0xFF, 0xFF, 0xFE, 0x3F]);
    }

    #[test]
    fn a_flipped_bit_is_no_answer() {
        let mut got = [0xFF, 3, 100, 6, 0, 0, 7, 0x83, 0];
        got[8] = sum(&got[..8]);
        let ask = |frame: &Frame| answer(frame, Address(3), Operation::GetAxis);
        assert_eq!(ask(&got), Some(Reply::Done(0x783)));
        for bit in 0..72 {
            let mut broken = got;
            broken[bit / 8] ^= 1 << (bit % 8);
            assert_eq!(ask(&broken), None);
        }
    }
}
