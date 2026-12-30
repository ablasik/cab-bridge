//! From the sensor of a lever to its position.

use crate::chips::angle;
use crate::field::Field;
use crate::hardware::{Analog, Hardware};
use crate::health::{LeverWatch, MagnetStatus};
use crate::lever::{LeverConfig, LeverFilter, Position, Raw, Source};
use crate::module::ModuleId;
use crate::motor::{MotorFault, MotorState};
use crate::motors::MotorWires;
use crate::state::{CurveUse, LeverState, LeverStatus};
use crate::time::{Duration, Instant, millis, seconds, since};

/// The sum of 16 readings of 12 bits, shifted down to 14 bits.
pub fn oversampled(hardware: &mut impl Hardware, input: Analog) -> u16 {
    let sum: u32 = (0..16).map(|_| u32::from(hardware.sample(input))).sum();
    u16::try_from(sum >> 2).unwrap_or(u16::MAX)
}

/// What a sensor says about its lever.
enum Sample {
    Good(Raw),
    /// Nothing new: a single miss, or not its turn.
    Missing,
    Broken(LeverStatus),
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LeverInput {
    source: Option<Source>,
    filter: LeverFilter,
    status: LeverStatus,
    agc: u8,
    checked: Option<Instant>,
    sampled: Option<Instant>,
    watch: LeverWatch,
}

impl LeverInput {
    /// Longest time a new sample of a lever stands for.
    pub const STEP: Duration = millis(50);
    const RETRY: Duration = seconds(1);
    /// A sensor may miss some readings, for example while the settings are saved.
    const GRACE: Duration = millis(100);

    pub fn update<H: Hardware, W: MotorWires>(
        &mut self,
        field: &mut Field<H, W>,
        lever: Option<&LeverConfig>,
        powered: bool,
        now: Instant,
    ) {
        let source = lever.map(|lever| lever.source);
        if self.source != source {
            *self = Self {
                source,
                ..Self::default()
            };
        }
        let Some(lever) = lever else {
            return;
        };
        let sampled = *self.sampled.get_or_insert(now);
        let sample = match lever.source {
            Source::Module(module) => module_sample(field, module, powered),
            Source::Angle => self.angle_sample(field, sampled, now),
            Source::PotGp26 => pot(field, Analog::Gp26),
            Source::PotGp27 => pot(field, Analog::Gp27),
            Source::PotGp28 => pot(field, Analog::Gp28),
        };
        let raw = match sample {
            Sample::Good(raw) => raw,
            Sample::Missing => return self.lose_after(lever, sampled, now),
            Sample::Broken(status) => {
                self.status = status;
                return self.lose_after(lever, sampled, now);
            }
        };
        self.status = if lever.calibrated() {
            LeverStatus::Ok
        } else {
            LeverStatus::NotCalibrated
        };
        let passed = since(now, sampled).clamp(millis(1), Self::STEP);
        self.filter.update(lever, raw, passed);
        self.watch.add(lever.source, raw, now);
        self.sampled = Some(now);
    }

    /// Without a sample the last position stays for a second.
    fn lose_after(&mut self, lever: &LeverConfig, sampled: Instant, now: Instant) {
        if since(now, sampled) > Self::RETRY {
            self.filter.lose(lever);
        }
    }

    fn angle_sample<H: Hardware, W: MotorWires>(
        &mut self,
        field: &mut Field<H, W>,
        sampled: Instant,
        now: Instant,
    ) -> Sample {
        let due = self
            .checked
            .is_none_or(|checked| since(now, checked) >= Self::RETRY);
        if matches!(self.status, LeverStatus::NoSensor | LeverStatus::NoMagnet) && !due {
            return Sample::Missing;
        }
        // With the magnet in every reading: without it the angle means nothing.
        let answer = field.read(angle::CHIP, angle::STATUS);
        let broken = if let Ok([status, high, low]) = answer {
            let magnet = MagnetStatus::from_bits_retain(status);
            self.watch.set_magnet(magnet);
            if magnet.contains(MagnetStatus::DETECTED) {
                if due {
                    self.checked = Some(now);
                    let gain = field.read(angle::CHIP, angle::GAIN);
                    self.agc = gain.map_or(self.agc, |[gain]| gain);
                }
                return Sample::Good(Raw(u16::from_be_bytes([high & 0x0F, low])));
            }
            LeverStatus::NoMagnet
        } else {
            self.watch.lose();
            LeverStatus::NoSensor
        };
        if since(now, sampled) < Self::GRACE {
            return Sample::Missing;
        }
        self.checked = Some(now);
        Sample::Broken(broken)
    }

    /// For the game: nothing from a lever without a calibration.
    pub fn position(&self, lever: Option<&LeverConfig>) -> Option<Position> {
        let lever = lever.filter(|lever| lever.calibrated());
        lever.and_then(|_| self.filter.now().position)
    }

    pub fn state(&self, lever: Option<&LeverConfig>, curve: Option<CurveUse>) -> LeverState {
        let returns =
            lever.is_some_and(|lever| lever.neutral.is_some() || lever.cruise_from_stop());
        LeverState {
            raw: self.filter.raw().unwrap_or_default(),
            status: self.status,
            agc: self.agc,
            held: self.status == LeverStatus::Ok && self.filter.now().held && returns,
            curve,
        }
    }
}

fn pot<H: Hardware, W>(field: &mut Field<H, W>, input: Analog) -> Sample {
    Sample::Good(Raw(oversampled(&mut field.hardware, input)))
}

/// The angle from the motor chip of a lever module.
fn module_sample<H, W: MotorWires>(field: &Field<H, W>, id: ModuleId, powered: bool) -> Sample {
    let motors = &field.motors;
    let module = motors.module(id);
    if let Some(position) = module.position() {
        return Sample::Good(position.raw());
    }
    let view = module.view();
    let again = matches!(view.fault, MotorFault::Held | MotorFault::Restarted);
    let starts = module.present() && (view.state != MotorState::Resting || again);
    Sample::Broken(if !powered {
        LeverStatus::NoPower
    } else if starts || !motors.searched() {
        LeverStatus::Searching
    } else {
        LeverStatus::NoSensor
    })
}

impl LeverInput {
    pub const fn watch(&self) -> LeverWatch {
        self.watch
    }

    pub const fn status(&self) -> LeverStatus {
        self.status
    }

    /// Pushed into its emergency zone.
    pub const fn emergency(&self) -> bool {
        self.source.is_some() && self.filter.now().emergency
    }
}
