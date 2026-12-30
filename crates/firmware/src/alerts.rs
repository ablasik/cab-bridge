//! Which faults of the desk the driver has to hear.

use crate::config::{Config, LEVERS, UsedLever};
use crate::lever::{Emergency, LeverKind};
use crate::motor::MotorFault;
use crate::sound::Faults;
use crate::state::{InputState, LeverState, LeverStatus};

fn state_of(state: &InputState, used: &UsedLever<'_>) -> LeverState {
    state.levers.get(used.number).copied().unwrap_or_default()
}

/// Whether levers that look for their zero count as working.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Searching {
    Works,
    Fails,
}

/// The emergency brake at the end of a lever is the only one on a small desk: say so when it is off, or when no lever has
/// one. The last position of a train brake counts as well.
pub fn emergency_lost(state: &InputState, config: &Config, searching: Searching) -> bool {
    let mut any = false;
    for used in config.used() {
        let lever = used.lever;
        let brake = lever.kind == LeverKind::Brake;
        if lever.cruise_from_stop() || (!brake && lever.emergency == Emergency::ZERO) {
            continue;
        }
        let works = match state_of(state, &used).status {
            LeverStatus::Searching => searching == Searching::Works,
            LeverStatus::Ok => brake || lever.neutral.is_some(),
            LeverStatus::Off
            | LeverStatus::NoSensor
            | LeverStatus::NoMagnet
            | LeverStatus::NotCalibrated
            | LeverStatus::NoPower => false,
        };
        if !brake && !works {
            return true;
        }
        any |= works;
    }
    !any
}

/// One bit for each missing module, each lever fault and each supply condition.
pub fn fault_kinds(state: &InputState, config: &Config) -> Faults {
    const FIRST_LEVER: usize = 8;
    const SUPPLY: usize = FIRST_LEVER + 3 * LEVERS;
    const _: () = assert!(SUPPLY + 4 <= Faults::BITS);
    let mut faults = Faults::from_bits_retain(state.lost.bits().into());
    for used in config.used() {
        let now = state_of(state, &used);
        let motor = used
            .lever
            .source
            .module()
            .map(|module| state.motors.of(module));
        let broken = motor.is_some_and(|motor| motor.fault != MotorFault::None);
        let blind = matches!(now.status, LeverStatus::NoSensor | LeverStatus::NoMagnet);
        let held = now.held && now.status != LeverStatus::Searching;
        let bit = FIRST_LEVER + used.number;
        faults.set(Faults::bit(bit), state.supply.lamps && broken);
        faults.set(Faults::bit(bit + LEVERS), blind);
        faults.set(Faults::bit(bit + 2 * LEVERS), held);
    }
    let supply = state.supply;
    let conditions = [
        supply.faults.lamp_short,
        supply.faults.weak_five,
        !supply.lamps,
        emergency_lost(state, config, Searching::Works),
    ];
    for (bit, condition) in (SUPPLY..).zip(conditions) {
        faults.set(Faults::bit(bit), condition);
    }
    faults
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Layout;
    use crate::lever::LeverConfig;
    use crate::module::{ModuleId, ModuleSet};

    #[test]
    fn every_fault_has_its_own_bit() {
        let mut config = Config::new(Layout::Platform);
        let source = crate::lever::Source::Module(ModuleId::LEFT_FIRST);
        config.levers[0] = Some(LeverConfig::new(source, LeverKind::Brake));
        let mut state = InputState::default();
        state.supply.lamps = true;
        state.levers[0].status = LeverStatus::Searching;
        assert!(fault_kinds(&state, &config).is_empty());
        state.supply.faults.lamp_short = true;
        let lamp = fault_kinds(&state, &config);
        state.supply.faults.lamp_short = false;
        state.supply.faults.weak_five = true;
        let five = fault_kinds(&state, &config);
        assert!(!lamp.is_empty() && !five.is_empty() && !lamp.intersects(five));
        state.lost = ModuleSet::LEFT_SECOND;
        let lost = fault_kinds(&state, &config);
        assert!(lost.contains(five) && lost != five);
        state.levers[0].status = LeverStatus::NoSensor;
        assert_ne!(fault_kinds(&state, &config), lost);
    }
}
