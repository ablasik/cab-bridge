//! What the line on top warns of.

use crate::config::UsedLever;
use crate::desk::Desk;
use crate::module::{ModuleId, Place, Side};
use crate::motor::MotorFault;
use crate::platform::Platform;
use crate::state::{InputState, LeverStatus};
use crate::time::seconds;
use alloc::borrow::ToOwned as _;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The charger is read a moment after the start.
pub fn weak_charger<P: Platform>(desk: &Desk<P>, state: &InputState) -> bool {
    !state.supply.lamps && desk.now().as_ticks() > seconds(3).as_ticks()
}

pub fn charger_text<P: Platform>(desk: &Desk<P>, state: &InputState) -> &'static str {
    if state.board.power {
        desk.say("Za słaba ładowarka", "Charger too weak")
    } else {
        desk.say(
            "Układ zasilania nie odpowiada",
            "Power chip does not answer",
        )
    }
}

pub fn charger_help<P: Platform>(desk: &Desk<P>, state: &InputState) -> &'static str {
    if state.board.power {
        desk.say("Potrzeba USB-C 30 W, 20 V", "Needs USB-C 30 W, 20 V")
    } else {
        desk.say(
            "Odłącz USB-C i podłącz znowu",
            "Unplug USB-C, then plug it in",
        )
    }
}

fn lost_module<P: Platform>(desk: &Desk<P>, module: ModuleId) -> String {
    let number = match module.place {
        Place::First => 1,
        Place::Second => 2,
    };
    let side = match module.side {
        Side::Left => desk.say("Lewy moduł", "Left module"),
        Side::Right => desk.say("Prawy moduł", "Right module"),
    };
    format!(
        "{side} {number} {}",
        desk.say("nie działa", "does not work")
    )
}

/// What the driver has to know about this lever. A brake without its sensor stays where it was.
fn lever_fault<P: Platform>(
    desk: &Desk<P>,
    state: &InputState,
    used: &UsedLever<'_>,
) -> Option<String> {
    let number = used.number + 1;
    let now = state.levers.get(used.number)?;
    // What its motor says names the fault better than the lever that has no angle because of it.
    let module = used.lever.source.module();
    let motor = module.map(|module| state.motors.of(module));
    let broken = motor.filter(|motor| motor.fault != MotorFault::None && state.supply.lamps);
    if let Some(motor) = broken {
        let text = motor.fault.text();
        let text = desk.say(text.polish, text.english);
        return Some(format!(
            "{} {number}: {text}",
            desk.say("Dźwignia", "Lever")
        ));
    }
    let polish = match now.status {
        LeverStatus::Searching => format!("Dźwignia {number} szuka zera, puść ją"),
        LeverStatus::NoSensor | LeverStatus::NoMagnet => format!("Dźwignia {number} nie działa!"),
        _ if !now.held => return None,
        _ if used.lever.cruise_from_stop() => format!("Tempomat {number} ustaw na OFF"),
        LeverStatus::Off | LeverStatus::Ok | LeverStatus::NotCalibrated | LeverStatus::NoPower => {
            format!("Dźwignię {number} ustaw na 0")
        }
    };
    let english = match now.status {
        LeverStatus::Searching => format!("Lever {number} finds its zero, let go"),
        LeverStatus::NoSensor | LeverStatus::NoMagnet => format!("Lever {number} does not work!"),
        _ if used.lever.cruise_from_stop() => format!("Set cruise lever {number} to OFF"),
        LeverStatus::Off | LeverStatus::Ok | LeverStatus::NotCalibrated | LeverStatus::NoPower => {
            format!("Move lever {number} to 0")
        }
    };
    Some(desk.say(&polish, &english).to_owned())
}

/// In the order they take their turns. Of the controls only the first that does not work as the driver expects.
pub fn all<P: Platform>(desk: &Desk<P>, state: &InputState) -> Vec<String> {
    let mut all = Vec::new();
    let lost = state.lost.modules().next();
    let module = lost.map(|module| lost_module(desk, module));
    let levers = || {
        let mut used = desk.config.used();
        used.find_map(|used| lever_fault(desk, state, &used))
    };
    all.extend(module.or_else(levers));
    let mut add = |is: bool, text: &str| {
        if is {
            all.push(text.to_owned());
        }
    };
    let faults = state.supply.faults;
    add(
        faults.weak_five,
        desk.say("Awaria zasilania 5 V", "Fault of the 5 V supply"),
    );
    add(
        faults.lamp_short,
        desk.say("Zwarcie zasilania lampek", "Short in the lamp supply"),
    );
    add(
        super::no_emergency_brake(desk, state),
        desk.say("Brak hamulca nagłego!", "No emergency brake!"),
    );
    let weak = weak_charger(desk, state);
    add(weak, charger_text(desk, state));
    add(weak, charger_help(desk, state));
    all
}
